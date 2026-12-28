#!/usr/bin/env bash
# 把一个已发布的版本同步到 Cloudflare R2 镜像（https://dl.mousetroke.com），GitHub 连不上时客户端改从这里更新。
#
# 用法：scripts/r2-upload.sh <标签> <目录>
#   目录里要有 mousetroke.exe、mousetroke-portable.zip、Mousetroke.dmg、mousetroke_amd64.deb、SHA256SUMS.txt。
#   环境变量：R2_ACCESS_KEY_ID、R2_SECRET_ACCESS_KEY、R2_ENDPOINT（不含桶名）、GH_TOKEN、GH_REPO。
#
# 布局：
#   <标签>/<文件>        长期缓存，内容不再变
#   latest/<文件>        给 README、官网的镜像下载链接，5 分钟缓存
#   latest.json          与 GitHub 发布接口同格式，下载地址指向 <标签>/，5 分钟缓存
#   latest.txt           版本标记（自动检查更新先读它），5 分钟缓存
# 只有该标签是 GitHub 上的最新版本时才更新 latest*；版本文件先传，latest.json、latest.txt 最后传。
set -euo pipefail

tag=${1:?标签}
dir=${2:?目录}
bucket=mousetroke-releases
public=https://dl.mousetroke.com
files=(mousetroke.exe mousetroke-portable.zip Mousetroke.dmg mousetroke_amd64.deb SHA256SUMS.txt)

[[ $tag =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "标签格式不对：$tag" >&2; exit 1; }
cd "$dir"
for f in "${files[@]}"; do [[ -f $f ]] || { echo "缺少 $f" >&2; exit 1; }; done
sha256sum --check --ignore-missing SHA256SUMS.txt

export AWS_ACCESS_KEY_ID=$R2_ACCESS_KEY_ID AWS_SECRET_ACCESS_KEY=$R2_SECRET_ACCESS_KEY AWS_DEFAULT_REGION=auto
# 新版 AWS CLI 默认附加的校验头 R2 不一定支持，只在必要时计算
export AWS_REQUEST_CHECKSUM_CALCULATION=when_required AWS_RESPONSE_CHECKSUM_VALIDATION=when_required

content_type() {
  case $1 in
    *.exe) echo application/vnd.microsoft.portable-executable ;;
    *.zip) echo application/zip ;;
    *.dmg) echo application/x-apple-diskimage ;;
    *.deb) echo application/vnd.debian.binary-package ;;
    *.json) echo 'application/json; charset=utf-8' ;;
    *) echo 'text/plain; charset=utf-8' ;;
  esac
}
put() { # 本地文件 远端路径 缓存策略
  aws s3 cp "$1" "s3://$bucket/$2" --endpoint-url "$R2_ENDPOINT" --only-show-errors \
    --content-type "$(content_type "$1")" --cache-control "$3"
  echo "已上传 $2"
}

for f in "${files[@]}"; do put "$f" "$tag/$f" 'public, max-age=31536000, immutable'; done

latest=$(gh api "repos/$GH_REPO/releases/latest" --jq .tag_name)
if [[ $latest != "$tag" ]]; then
  echo "$tag 不是 GitHub 上的最新版本（$latest），只上传版本目录"
  exit 0
fi

names=$(printf '%s\n' "${files[@]}" | jq -R . | jq -s -c .)
gh api "repos/$GH_REPO/releases/tags/$tag" | jq --arg base "$public/$tag/" --argjson names "$names" '{
  tag_name, draft, prerelease, html_url, body,
  assets: [.assets[] | select(.name as $n | $names | index($n)) | {name, size, browser_download_url: ($base + .name)}]
}' > latest.json
[[ $(jq '.assets | length' latest.json) == "${#files[@]}" ]] || { echo "latest.json 的文件数不对" >&2; exit 1; }
printf '%s\n' "$tag" > latest.txt

for f in "${files[@]}"; do put "$f" "latest/$f" 'public, max-age=300'; done
put latest.json latest.json 'public, max-age=300'
put latest.txt latest.txt 'public, max-age=300'

# 从公开地址读回核对（加查询参数绕过 CDN 缓存）
nocache="?r=$RANDOM$RANDOM"
[[ $(curl -fsS "$public/latest.txt$nocache") == "$tag" ]] || { echo "镜像 latest.txt 不对" >&2; exit 1; }
[[ $(curl -fsS "$public/latest.json$nocache" | jq -r .tag_name) == "$tag" ]] || { echo "镜像 latest.json 不对" >&2; exit 1; }
for f in mousetroke.exe Mousetroke.dmg mousetroke_amd64.deb; do
  want=$(awk -v f="$f" '$2 == f || $2 == "*" f { print $1 }' SHA256SUMS.txt)
  got=$(curl -fsS "$public/$tag/$f$nocache" | sha256sum | cut -d' ' -f1)
  [[ $got == "$want" ]] || { echo "镜像 $tag/$f 校验和不符" >&2; exit 1; }
done
echo "镜像同步完成：$public/$tag/"
