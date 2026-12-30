//! 大模型服务商目录：地址、申请密钥的页面、能看图的模型，以及怎么从服务商的接口更新模型列表。
//! 数据都在 `assets/llm-vendors.json`，更新目录只改那个文件。

use super::Error;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::sync::OnceLock;

/// 目录原文，设置界面也用它。
pub const JSON: &str = include_str!("../../assets/llm-vendors.json");

/// 可以并进请求的“关闭或调低思考”字段。
const THINKING_FIELDS: [&str; 5] = ["thinking", "enable_thinking", "reasoning_effort", "reasoning", "chat_template_kwargs"];

/// 翻页读模型列表时最多读几页。
const MAX_PAGES: usize = 10;

#[derive(Deserialize)]
struct Catalog {
    vendors: Vec<Vendor>,
}

#[derive(Deserialize)]
pub struct Vendor {
    pub id: String,
    /// 分组：cn / cloud / global / local。
    pub group: String,
    /// 接口地址，`{名称}` 由用户填的 `fields` 替换。
    pub base: String,
    #[serde(default)]
    pub fields: Vec<String>,
    /// 申请密钥的页面。
    #[serde(default)]
    pub key_url: Option<String>,
    #[serde(default)]
    pub privacy_url: Option<String>,
    #[serde(default)]
    pub api: Option<Api>,
    pub models: Vec<Model>,
}

/// 怎样从服务商读模型列表。字段路径用 `.` 分隔。
#[derive(Deserialize)]
pub struct Api {
    /// 相对于接口地址所在的域名，密钥不会发到别处；`{page}` 是页码。
    path: String,
    list: String,
    /// 能不能看图：布尔值，或者包含 image 的数组。没有这一项表示服务商没有标明。
    #[serde(default)]
    vision: Option<String>,
    /// 另一个条件：字段等于这个值，或者数组里有它。
    #[serde(default)]
    also: Option<(String, Value)>,
    /// 不需要密钥。
    #[serde(default)]
    public: bool,
    /// ID 含有这些内容的不要（自动路由、只支持别的接口的型号）。
    #[serde(default)]
    skip: Vec<String>,
}

#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Model {
    pub id: String,
    pub name: String,
    /// `2026-12-04` 或 `2026-12`。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub released: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub preview: bool,
    /// 下线日期。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retires: Option<String>,
    /// 专门识字的模型，不能翻译。
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub ocr: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub free: bool,
    #[serde(skip_serializing)]
    aliases: Vec<String>,
    #[serde(skip_serializing)]
    thinking: Map<String, Value>,
}

/// 按 ID 找服务商；“自定义”不在目录里。
pub fn vendor(id: &str) -> Option<&'static Vendor> {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| serde_json::from_str(JSON).expect("llm-vendors.json")).vendors.iter().find(|v| v.id == id)
}

impl Vendor {
    pub fn local(&self) -> bool {
        self.group == "local"
    }

    pub fn model(&self, id: &str) -> Option<&Model> {
        self.models.iter().find(|m| m.id == id || m.aliases.iter().any(|a| a == id))
    }

    /// 读模型列表。`fetch(路径, 正文, 带不带密钥)` 发一次请求，正文为空时用 GET。从新到旧排好。
    pub fn list(&self, mut fetch: impl FnMut(&str, &[u8], bool) -> Result<Value, Error>) -> Result<Vec<Model>, Error> {
        let mut found = if self.id == "ollama" {
            ollama(fetch)?
        } else {
            let api = self.api.as_ref().ok_or(Error::BadReply)?;
            let (mut items, mut token) = (Vec::new(), String::new());
            for page in 1..=MAX_PAGES {
                let reply = fetch(&(api.path.replace("{page}", &page.to_string()) + &token), b"", !api.public)?;
                let list = at(&reply, &api.list).as_array().ok_or(Error::BadReply)?;
                items.extend(list.iter().cloned());
                let more = match reply["nextPageToken"].as_str().filter(|t| !t.is_empty()) {
                    Some(next) => {
                        token = format!("&pageToken={}", crate::vars::url_encode(next));
                        true
                    }
                    None => api.path.contains("{page}") && !list.is_empty() && at(&reply, "output.total").as_u64().is_some_and(|n| n > items.len() as u64),
                };
                if !more {
                    break;
                }
            }
            items.iter().filter(|item| api.accepts(item)).filter_map(|item| self.describe(item)).collect()
        };
        // 同一个型号的别名和重复项只留一个
        let ids: Vec<String> = found.iter().map(|m| m.id.clone()).collect();
        let mut seen = std::collections::HashSet::new();
        found.retain(|m| {
            let alias = self.model(&m.id).is_some_and(|known| known.id != m.id && ids.contains(&known.id));
            !alias && seen.insert(m.id.clone())
        });
        found.sort_by(|a, b| b.released.cmp(&a.released));
        if found.is_empty() { Err(Error::NoModel) } else { Ok(found) }
    }

    /// 接口里的一项。目录里有的用目录的名称和日期。
    fn describe(&self, item: &Value) -> Option<Model> {
        let text = |keys: &[&str]| keys.iter().find_map(|k| item[*k].as_str().filter(|s| !s.is_empty())).map(str::to_string);
        let id = text(&["id", "model", "key", "name"])?;
        if let Some(known) = self.model(&id) {
            return Some(Model { id, ..known.clone() });
        }
        let name = text(&["display_name", "displayName", "model_name", "name"]).unwrap_or_else(|| id.clone());
        let released = ["published_time", "released", "created", "created_at"].iter().find_map(|k| date(&item[*k]));
        Some(Model { id, name, released, ..Default::default() })
    }
}

impl Api {
    fn accepts(&self, item: &Value) -> bool {
        let id = item["id"].as_str().unwrap_or_default();
        if self.skip.iter().any(|s| id.contains(s.as_str()) || item["model"].as_str().is_some_and(|m| m.contains(s.as_str()))) {
            return false;
        }
        let Some(vision) = &self.vision else { return true };
        // 输出形式和输入形式写在一起：有的话要能输出文字
        let output = at(item, &vision.replace("input_mod", "output_mod").replace("request_", "response_").replace("modalities.input", "modalities.output"));
        let writes = !output.is_array() || has(output, "text");
        let looks = at(item, vision);
        (looks == &Value::Bool(true) || has(looks, "image")) && writes && self.also.as_ref().is_none_or(|(path, want)| {
            let found = at(item, path);
            found == want || found.as_array().is_some_and(|a| a.contains(want))
        })
    }
}

/// Ollama：列出已下载的模型，再逐个问能不能看图。云端模型会把图片发出去，不列。
fn ollama(mut fetch: impl FnMut(&str, &[u8], bool) -> Result<Value, Error>) -> Result<Vec<Model>, Error> {
    let tags = fetch("/api/tags", b"", false)?;
    let mut found = Vec::new();
    for item in tags["models"].as_array().ok_or(Error::BadReply)? {
        let Some(id) = item["model"].as_str().or(item["name"].as_str()) else { continue };
        if item["remote_host"].as_str().is_some_and(|h| !h.is_empty()) || id.ends_with("cloud") {
            continue;
        }
        let show = fetch("/api/show", json!({ "model": id }).to_string().as_bytes(), false)?;
        if has(&show["capabilities"], "vision") {
            found.push(Model { id: id.into(), name: id.into(), ..Default::default() });
        }
    }
    Ok(found)
}

/// 关闭或调低思考的字段。只对目录里的模型加，别的模型不一定认识这些字段。
pub fn thinking(vendor_id: &str, model: &str) -> Map<String, Value> {
    let fields = vendor(vendor_id).and_then(|v| v.model(model)).map(|m| m.thinking.clone()).unwrap_or_default();
    fields.into_iter().filter(|(k, _)| THINKING_FIELDS.contains(&k.as_str())).collect()
}

fn at<'a>(value: &'a Value, path: &str) -> &'a Value {
    path.split('.').fold(value, |v, key| &v[key])
}

fn has(list: &Value, word: &str) -> bool {
    list.as_array().is_some_and(|a| a.iter().any(|v| v.as_str().is_some_and(|s| s.eq_ignore_ascii_case(word))))
}

/// 时间戳（秒或毫秒）或日期文字，取到日。
fn date(value: &Value) -> Option<String> {
    if let Some(text) = value.as_str() {
        let day = text.get(..10)?;
        return day.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() }).then(|| day.into());
    }
    let n = value.as_f64().filter(|n| *n > 0.0)? as i64;
    let secs = if n > 100_000_000_000 { n / 1000 } else { n };
    let (y, m, d) = crate::schema::civil_date(secs / 86400);
    Some(format!("{y:04}-{m:02}-{d:02}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::llm::endpoint;

    fn catalog() -> Vec<Vendor> {
        serde_json::from_str::<Catalog>(JSON).unwrap().vendors
    }

    #[test]
    fn catalog_is_consistent() {
        let raw: Value = serde_json::from_str(JSON).unwrap();
        let mut ids = std::collections::HashSet::new();
        for (v, raw) in catalog().iter().zip(raw["vendors"].as_array().unwrap()) {
            assert!(ids.insert(v.id.clone()) && v.id != "custom", "{}", v.id);
            assert!(["cn", "cloud", "global", "local"].contains(&v.group.as_str()), "{}", v.id);
            assert!(["no", "may", "varies", "unknown", "local"].contains(&raw["training"].as_str().unwrap()), "{}", v.id);
            for url in [&raw["key_url"], &raw["privacy_url"]] {
                assert!(url.is_null() || url.as_str().unwrap().starts_with("https://"), "{}", v.id);
            }
            assert_eq!(raw["key_url"].is_null(), v.local(), "{}", v.id);
            // 占位符都有对应的输入框，填好后是合法地址
            let base = v.fields.iter().fold(v.base.clone(), |b, f| b.replace(&format!("{{{f}}}"), "x1"));
            assert!(endpoint(&base).is_ok(), "{base}");
            assert_eq!(base.starts_with("http://"), v.local(), "{base}");
            // 从新到旧，默认模型在列表里
            assert!(v.models.windows(2).all(|w| w[0].released >= w[1].released), "{}", v.id);
            let default = raw["default"].as_str();
            assert_eq!(default.is_some(), !v.models.is_empty(), "{}", v.id);
            assert!(default.is_none_or(|d| v.models.iter().any(|m| m.id == d)), "{}", v.id);
            for m in &v.models {
                assert!(m.thinking.keys().all(|k| THINKING_FIELDS.contains(&k.as_str())), "{} {}", v.id, m.id);
            }
            // 没有内置清单的，要能从接口取，或者由用户填部署名
            assert!(!v.models.is_empty() || v.api.is_some() || v.id == "ollama" || v.fields.contains(&"deployment".into()), "{}", v.id);
        }
    }

    #[test]
    fn thinking_fields_only_for_known_models() {
        assert_eq!(Value::Object(thinking("aliyun-cn", "qwen3.8-flash")), json!({ "enable_thinking": false }));
        assert_eq!(Value::Object(thinking("deepseek", "deepseek-v4-flash")), json!({ "thinking": { "type": "disabled" } }), "别名");
        for (v, m) in [("aliyun-cn", "my-model"), ("custom", "qwen3.8-flash"), ("openai", "qwen3.8-flash"), ("aliyun-cn", "qwen3.5-ocr")] {
            assert!(thinking(v, m).is_empty(), "{v} {m}");
        }
    }

    #[test]
    fn model_lists_keep_only_models_that_read_images() {
        let list = |id: &str, reply: Value| vendor(id).unwrap().list(|_, _, _| Ok(reply.clone())).map(|l| l.into_iter().map(|m| (m.id, m.name, m.released.unwrap_or_default())).collect::<Vec<_>>());
        let item = |id: &str, name: &str, date: &str| (id.to_string(), name.to_string(), date.to_string());
        // 百炼：目录里有的用目录的名称和日期，新出的用接口的；纯文字、只画图的不要
        let modal = |i: &str, o: &str| json!({ "request_modality": ["Text", i], "response_modality": [o] });
        assert_eq!(
            list("aliyun-cn", json!({ "output": { "total": 4, "models": [
                { "model": "qwen3.8-flash", "name": "x", "published_time": "2020-01-01 00:00:00", "inference_metadata": modal("Image", "Text") },
                { "model": "qwen9-vl", "name": "Qwen9 VL", "published_time": "2027-01-02 00:00:00", "inference_metadata": modal("Image", "Text") },
                { "model": "text-only", "inference_metadata": modal("Text", "Text") },
                { "model": "painter", "inference_metadata": modal("Image", "Image") },
            ] } })),
            Ok(vec![item("qwen9-vl", "Qwen9 VL", "2027-01-02"), item("qwen3.8-flash", "Qwen3.8 Flash", "2026-08-26")])
        );
        assert_eq!(
            list("openrouter", json!({ "data": [
                { "id": "openrouter/auto", "created": 1, "architecture": { "input_modalities": ["image"], "output_modalities": ["text"] } },
                { "id": "a/batch", "endpoints": ["/api/v1/batches"], "architecture": { "input_modalities": ["image"], "output_modalities": ["text"] } },
                { "id": "a/old", "name": "Old", "created": 1700000000, "endpoints": ["/api/v1/chat/completions"], "architecture": { "input_modalities": ["text", "image"], "output_modalities": ["text"] } },
                { "id": "a/new", "name": "New", "created": 1790000000, "endpoints": ["/api/v1/chat/completions"], "architecture": { "input_modalities": ["image"], "output_modalities": ["text"] } },
            ] })),
            Ok(vec![item("a/new", "New", "2026-09-21"), item("a/old", "Old", "2023-11-14")])
        );
        assert_eq!(
            list("fireworks", json!({ "models": [
                { "name": "accounts/fireworks/models/a", "displayName": "A", "supportsImageInput": true, "supportsServerless": true },
                { "name": "accounts/fireworks/models/b", "displayName": "B", "supportsImageInput": true, "supportsServerless": false },
            ] })),
            Ok(vec![item("accounts/fireworks/models/a", "A", "")])
        );
        assert_eq!(list("anthropic", json!({ "data": [{ "id": "claude-x", "display_name": "Claude X", "created_at": "2027-01-05T00:00:00Z", "capabilities": { "image_input": { "supported": true } } }] })), Ok(vec![item("claude-x", "Claude X", "2027-01-05")]));
        // 本机的 LM Studio
        assert_eq!(list("lmstudio", json!({ "models": [{ "key": "g/v", "display_name": "V", "capabilities": { "vision": true } }, { "key": "g/t", "capabilities": { "vision": false } }, { "key": "emb" }] })), Ok(vec![item("g/v", "V", "")]));
        // 没有标明能不能看图的，除自动路由外都列出来
        assert_eq!(list("modelscope", json!({ "data": [{ "id": "Q/a", "created": 1790000000 }, { "id": "Q/a:auto" }] })), Ok(vec![item("Q/a", "Q/a", "2026-09-21")]));
        // 一个都没有或格式不对时报错，界面继续用内置清单
        assert_eq!(list("openrouter", json!({ "data": [] })), Err(Error::NoModel));
        assert_eq!(list("openrouter", json!({ "error": "x" })), Err(Error::BadReply));
    }

    #[test]
    fn model_lists_are_read_page_by_page() {
        let mut asked = Vec::new();
        let page = |id: &str| json!({ "output": { "total": 2, "models": [{ "model": id, "inference_metadata": { "request_modality": ["Image"] } }] } });
        let found = vendor("aliyun-cn").unwrap().list(|path, _, key| {
            asked.push(path.rsplit('=').next().unwrap().to_string());
            assert!(key);
            Ok(page(&format!("m{}", asked.len())))
        });
        assert_eq!((found.unwrap().len(), asked), (2, vec!["1".to_string(), "2".into()]));
        let mut asked = 0;
        let model = json!({ "name": "a", "supportsImageInput": true, "supportsServerless": true });
        vendor("fireworks")
            .unwrap()
            .list(|path, _, _| {
                asked += 1;
                assert_eq!(path.ends_with("&pageToken=a%2Fb"), asked == 2, "{path}");
                Ok(json!({ "models": [model], "nextPageToken": if asked == 1 { "a/b" } else { "" } }))
            })
            .unwrap();
        assert_eq!(asked, 2);
    }

    #[test]
    fn ollama_lists_downloaded_vision_models() {
        let found = vendor("ollama").unwrap().list(|path, body, key| {
            assert!(!key);
            Ok(match path {
                "/api/tags" => json!({ "models": [{ "model": "gemma4:12b" }, { "model": "llama:8b" }, { "model": "big:cloud" }, { "model": "far", "remote_host": "https://ollama.com" }] }),
                _ => json!({ "capabilities": if String::from_utf8_lossy(body).contains("gemma") { vec!["completion", "vision"] } else { vec!["completion"] } }),
            })
        });
        assert_eq!(found.unwrap().into_iter().map(|m| m.id).collect::<Vec<_>>(), ["gemma4:12b"]);
    }
}
