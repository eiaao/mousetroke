//! 系统自带的文字识别（Vision），放在用完即退的子进程里：识别过一次就会常驻几十 MB 内存。
//! 图从标准输入传、文字从标准输出回，不写日志、不落盘。
//!
//! 每台电脑第一次识别之前系统要先为本应用编译模型，约一分钟，之后很快；[`warm`] 提前在后台做。
use super::capture::Image;
use super::Task;
use mousetroke_core::ocr::{arrange, Line};
use objc2::{rc::Retained, AnyThread};
use objc2_app_kit::{NSBitmapImageRep, NSColor, NSDeviceRGBColorSpace, NSFont, NSGraphicsContext, NSRectFill, NSStringDrawing};
use objc2_core_foundation::{CFRetained, CGPoint, CGRect, CGSize};
use objc2_core_graphics::CGImage;
use objc2_foundation::{NSArray, NSDictionary, NSString};
use objc2_vision::{VNImageRequestHandler, VNRecognizeTextRequest, VNRequest, VNRequestTextRecognitionLevel};
use std::io::{Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Once};
use std::time::{Duration, Instant};

const RECOGNIZE_ARGUMENT: &str = "--recognize-text";
const WARM_ARGUMENT: &str = "--prepare-text-recognition";
/// 包括第一次编译模型的时间。
const LIMIT: Duration = Duration::from_secs(180);

/// 本次运行里识别成功过，或预热已完成：模型一定是准备好的。
static READY: AtomicBool = AtomicBool::new(false);

pub fn ready() -> bool {
    READY.load(Ordering::Relaxed)
}

/// 不管怎样结束，都不留下子进程。
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        // 已经退出的会报错，不影响回收
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// 识别图里的文字，按行排好；没有文字时返回空串。会等到识别结束，不能在主线程里调用。
pub fn recognize(image: &Image, task: &Task) -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let text = run(Command::new(exe).arg(RECOGNIZE_ARGUMENT), image, task, LIMIT)?;
    READY.store(true, Ordering::Relaxed);
    Ok(text)
}

fn run(command: &mut Command, image: &Image, task: &Task, limit: Duration) -> Result<String, String> {
    let deadline = Instant::now() + limit;
    // 不像 Windows 那样在四周加留白：实测 Vision 加了反而错得更多（1.51% → 2.84%）
    let size = [image.w as u32, image.h as u32];
    let bytes: Vec<u8> = size.iter().chain(&image.px).flat_map(|v| v.to_le_bytes()).collect();
    // 图备好了、交出去之前看最后一眼
    task.live()?;
    let mut child = Running(command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?);
    let mut input = child.0.stdin.take().expect("piped stdin");
    let mut output = child.0.stdout.take().expect("piped stdout");
    // 写图、读字都可能堵住：放到另外的线程，子进程一结束它们就跟着结束
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result = input.write_all(&bytes);
        drop(input);
        let mut text = String::new();
        let _ = tx.send(result.and_then(|_| output.read_to_string(&mut text)).map(|_| text));
    });
    loop {
        match rx.recv_timeout(Duration::from_millis(20)) {
            Ok(text) => {
                let text = text.map_err(|e| e.to_string())?;
                let status = child.0.wait().map_err(|e| e.to_string())?;
                return if status.success() { Ok(text) } else { Err(format!("Text recognition {status}")) };
            }
            Err(_) if task.cancelled() => return Err("Cancelled".into()),
            Err(_) if Instant::now() > deadline => return Err("Text recognition timed out".into()),
            Err(_) => {}
        }
    }
}

/// 在后台以最低优先级准备好识别模型，每次运行只做一次。
pub fn warm() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        std::thread::spawn(|| {
            let started = Instant::now();
            let status = std::env::current_exe().and_then(|exe| Command::new(exe).arg(WARM_ARGUMENT).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status());
            crate::log!("准备文字识别：{status:?}，{} ms", started.elapsed().as_millis());
            if status.is_ok_and(|s| s.success()) {
                READY.store(true, Ordering::Relaxed);
            }
        });
    });
}

/// 本进程是识别用的子进程时，做完就退出。
pub fn exit_if_child() {
    let mut args = std::env::args().skip(1);
    let work = match (args.next().as_deref(), args.next()) {
        (Some(RECOGNIZE_ARGUMENT), None) => serve,
        (Some(WARM_ARGUMENT), None) => prepare,
        _ => return,
    };
    // 下面用到的接口旧系统没有
    let result = if super::supported() { work() } else { Err("macOS 14 or later is required".into()) };
    std::process::exit(i32::from(result.is_err()));
}

fn serve() -> Result<(), String> {
    let mut bytes = Vec::new();
    std::io::stdin().read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    let Image { px, w, h } = decode(&bytes)?;
    let image = crate::labs::image(&px, w, h).ok_or("Create image")?;
    std::io::stdout().write_all(read(&image)?.as_bytes()).map_err(|e| e.to_string())
}

/// 宽、高，然后是每个像素；长度必须正好对上。
fn decode(bytes: &[u8]) -> Result<Image, String> {
    let words: Vec<u32> = bytes.chunks(4).map(|b| b.try_into().map(u32::from_le_bytes)).collect::<Result<_, _>>().map_err(|_| "Image data is incomplete")?;
    let [w, h, px @ ..] = &words[..] else { return Err("Image header is missing".into()) };
    let (w, h) = (*w as usize, *h as usize);
    if w == 0 || h == 0 || w.checked_mul(h) != Some(px.len()) {
        return Err("Image size does not match its data".into());
    }
    Ok(Image { px: px.to_vec(), w, h })
}

/// 中文和西文各有一套模型，各认一次才算准备好。
fn prepare() -> Result<(), String> {
    extern "C" {
        fn setpriority(which: i32, who: u32, priority: i32) -> i32;
    }
    // 安全：只降低本进程的优先级（PRIO_DARWIN_PROCESS、PRIO_DARWIN_BG）；失败时照常识别，只是不让路。
    unsafe { setpriority(4, 0, 0x1000) };
    for text in ["正在准备识别文字", "Preparing text recognition"] { // i18n:allow 只用来让模型认一遍，不给人看
        let image = draw(text)?;
        read(&image)?;
    }
    Ok(())
}

/// 把文字画成图，黑字白底。
pub(crate) fn draw(text: &str) -> Result<CFRetained<CGImage>, String> {
    let (w, h) = (480.0, 60.0);
    // 安全：由系统分配像素缓冲，参数描述 8 位 RGBA；字典的键值类型符合要求。
    unsafe {
        let rep = NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(), std::ptr::null_mut(), w as isize, h as isize, 8, 4, true, false, NSDeviceRGBColorSpace, 0, 0,
        )
        .ok_or("Create bitmap")?;
        let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&rep).ok_or("Create bitmap context")?;
        NSGraphicsContext::setCurrentContext(Some(&context));
        NSColor::whiteColor().setFill();
        NSRectFill(CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(w, h)));
        let font = NSFont::systemFontOfSize(28.0);
        let attributes = NSDictionary::from_slices(&[objc2_app_kit::NSFontAttributeName], &[font.as_ref()]);
        NSString::from_str(text).drawAtPoint_withAttributes(CGPoint::new(12.0, 12.0), Some(&attributes));
        NSGraphicsContext::setCurrentContext(None);
        rep.CGImage().map(Into::into).ok_or_else(|| "Create image".into())
    }
}

/// 识别一张图。框选的标注测试也直接用它验证盖住的文字不被识别。
pub(super) fn read(image: &CGImage) -> Result<String, String> {
    let request = VNRecognizeTextRequest::new();
    request.setRecognitionLevel(VNRequestTextRecognitionLevel::Accurate);
    // 日、韩、俄、德、法和繁体也能认出来：由系统自己判断语言
    request.setRecognitionLanguages(&NSArray::from_retained_slice(&["zh-Hans", "en-US"].map(NSString::from_str)));
    request.setUsesLanguageCorrection(true);
    request.setAutomaticallyDetectsLanguage(true);
    // 安全：图像在识别期间有效，选项为空。
    let handler = unsafe { VNImageRequestHandler::initWithCGImage_options(VNImageRequestHandler::alloc(), image, &NSDictionary::new()) };
    let requests: Retained<NSArray<VNRequest>> = NSArray::from_slice(&[request.as_ref()]);
    handler.performRequests_error(&requests).map_err(|e| format!("{} {}", e.domain(), e.code()))?;
    let (w, h) = (CGImage::width(Some(image)) as f64, CGImage::height(Some(image)) as f64);
    let line = |item: Retained<objc2_vision::VNRecognizedTextObservation>| {
        let text = item.topCandidates(1).firstObject()?.string().to_string();
        // Vision 用 0–1 的比例、左下原点；这里换成图像像素、左上原点
        // 安全：读取识别结果自己的外框。
        let b = unsafe { item.boundingBox() };
        let (left, top) = (b.origin.x * w, (1.0 - b.origin.y - b.size.height) * h);
        Some(Line { text, bounds: [left, top, left + b.size.width * w, top + b.size.height * h].map(|v| v as f32) })
    };
    Ok(arrange(request.results().map_or(vec![], |items| items.iter().filter_map(line).collect())))
}

#[cfg(test)]
mod tests {
    use super::super::{capture::{compose, Picture}, coords::{Part, Plan}};
    use super::*;
    use mousetroke_core::snip::Rect;

    fn image() -> Image {
        // 比管道的缓冲区大得多：子进程不读的话，写的一方会堵住
        Image { px: vec![0xFFFF_FFFF; 1000 * 1000], w: 1000, h: 1000 }
    }

    fn shell(script: &str, task: &Task, limit: Duration) -> Result<String, String> {
        run(Command::new("/bin/sh").args(["-c", script]), &image(), task, limit)
    }

    #[test]
    fn the_child_gets_the_whole_image_and_its_failure_is_not_an_empty_result() {
        let long = Duration::from_secs(20);
        let bytes = 8 + 1000 * 1000 * 4;
        assert_eq!(shell("wc -c | tr -d ' \\n'", &Task::default(), long), Ok(bytes.to_string()));
        assert!(shell("cat >/dev/null; exit 1", &Task::default(), long).is_err());
    }

    #[test]
    fn a_stuck_child_is_given_up_and_cancelling_does_not_wait() {
        let started = Instant::now();
        assert!(shell("exec sleep 30", &Task::default(), Duration::from_millis(200)).unwrap_err().contains("timed out"));
        // 识别到一半才取消
        let task = Task::default();
        let later = task.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            later.cancel();
        });
        assert_eq!(shell("exec sleep 30", &task, Duration::from_secs(20)), Err("Cancelled".into()));
        assert!(started.elapsed() < Duration::from_secs(5));
        // 备图的时候取消：不启动子进程，图不交出去
        let mark = std::env::temp_dir().join(format!("mousetroke-child-{}", std::process::id()));
        let big = Image { px: vec![0; 40_000_000], w: 8000, h: 5000 };
        let task = Task::default();
        let later = task.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(20));
            later.cancel();
        });
        let script = format!(": > '{}'; cat >/dev/null", mark.display());
        assert!(run(Command::new("/bin/sh").args(["-c", &script]), &big, &task, Duration::from_secs(20)).is_err());
        std::thread::sleep(Duration::from_millis(100));
        assert!(std::fs::remove_file(&mark).is_err(), "取消后仍启动了子进程");
    }

    #[test]
    fn the_child_refuses_an_image_whose_size_and_data_disagree() {
        let frame = |w: u32, h: u32, bytes: usize| decode(&[&w.to_le_bytes()[..], &h.to_le_bytes(), &vec![7; bytes]].concat()).map(|i| (i.px.len(), i.w, i.h)).ok();
        assert_eq!(frame(2, 3, 24), Some((6, 2, 3)));
        for (w, h, bytes) in [(2, 2, 4), (2, 2, 17), (2, 2, 20), (0, 0, 0), (0, 4, 0), (u32::MAX, u32::MAX, 4)] {
            assert_eq!(frame(w, h, bytes), None, "{w}×{h} {bytes}");
        }
        assert!(decode(&[0; 7]).is_err());
    }

    /// 识别 `MOUSETROKE_OCR_SAMPLES` 里的样本，和 `truth.json` 比字符错误率：
    /// 不计空白，全角、半角标点算同一个字。
    #[test]
    #[ignore = "要有样本，第一次运行要等系统编译模型"]
    fn samples_error_rate() {
        let dir = std::path::PathBuf::from(std::env::var("MOUSETROKE_OCR_SAMPLES").unwrap());
        let truth: Vec<serde_json::Value> = serde_json::from_str(&std::fs::read_to_string(dir.join("truth.json")).unwrap()).unwrap();
        let (mut wrong, mut total) = (0, 0);
        for item in truth {
            objc2::rc::autoreleasepool(|_| {
                let data = objc2_foundation::NSData::with_bytes(&std::fs::read(dir.join(item["file"].as_str().unwrap())).unwrap());
                let rep = NSBitmapImageRep::imageRepWithData(&data).unwrap();
                let picture = Picture(rep.CGImage().unwrap().into());
                // 和真的截图走同一条路：先变成像素，再识别
                let (w, h) = (CGImage::width(Some(&picture.0)), CGImage::height(Some(&picture.0)));
                let size = (w as i32, h as i32);
                let plan = Plan { size, parts: vec![Part { display: 0, source: Rect::default(), at: Rect::new(0, 0, size.0, size.1) }] };
                let image = compose(&plan, &[picture]).ok().unwrap();
                let text = read(&crate::labs::image(&image.px, w, h).unwrap()).unwrap();
                let expected = folded(item["text"].as_str().unwrap());
                wrong += distance(&expected, &folded(&text));
                total += expected.len();
            });
        }
        println!("{wrong}/{total} = {:.2}%", wrong as f64 / total as f64 * 100.0);
        // 样本要和定方案时的一样，错的不能比那时多
        assert_eq!(total, 13344);
        assert!(wrong <= 214);
    }

    fn folded(text: &str) -> Vec<char> {
        let fold = |c| match c {
            '\u{FF01}'..='\u{FF5E}' => char::from_u32(c as u32 - 0xFEE0).unwrap(),
            '“' | '”' | '„' => '"',
            '‘' | '’' => '\'',
            '。' => '.',
            '、' => ',',
            '—' | '–' => '-',
            c => c,
        };
        text.replace('…', "...").chars().filter(|c| !c.is_whitespace()).map(fold).collect()
    }

    fn distance(a: &[char], b: &[char]) -> usize {
        let mut row: Vec<usize> = (0..=b.len()).collect();
        for (i, x) in a.iter().enumerate() {
            let mut diagonal = std::mem::replace(&mut row[0], i + 1);
            for (j, y) in b.iter().enumerate() {
                let next = (diagonal + usize::from(x != y)).min(row[j] + 1).min(row[j + 1] + 1);
                diagonal = std::mem::replace(&mut row[j + 1], next);
            }
        }
        row[b.len()]
    }
}
