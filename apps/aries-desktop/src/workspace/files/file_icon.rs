use std::path::Path;

use gpui_kit::assets::IconName;

pub fn file_icon(path: impl AsRef<Path>) -> IconName {
    let path = path.as_ref();
    let name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
    match name {
        _ if name == ".env" || name.starts_with(".env.") => return IconName::FileKey,
        "Dockerfile" | "Containerfile" | "Cargo.lock" | "package-lock.json" | "yarn.lock"
        | "pnpm-lock.yaml" => return IconName::Package,
        "Makefile" | "Justfile" | "justfile" => return IconName::FileTerminal,
        ".gitignore" | ".gitattributes" | ".editorconfig" => return IconName::FileCog,
        _ => {},
    }
    let extension = path.extension().and_then(|extension| extension.to_str()).unwrap_or_default();
    match extension.to_ascii_lowercase().as_str() {
        "rs" | "java" | "kt" | "kts" | "c" | "h" | "cpp" | "hpp" | "cc" | "cs" | "go" | "py"
        | "rb" | "swift" | "js" | "jsx" | "ts" | "tsx" | "vue" | "svelte" | "html" | "htm"
        | "css" | "scss" | "sass" | "less" => IconName::FileCode,
        "json" | "jsonc" | "json5" => IconName::FileBraces,
        "toml" | "yaml" | "yml" | "ini" | "conf" | "config" | "xml" | "properties" => {
            IconName::FileCog
        },
        "md" | "mdx" | "txt" | "rst" | "log" => IconName::FileText,
        "sh" | "bash" | "zsh" | "fish" | "ps1" | "bat" | "cmd" => IconName::FileTerminal,
        "svg" | "png" | "jpg" | "jpeg" | "gif" | "webp" | "ico" | "bmp" | "avif" | "tif"
        | "tiff" => IconName::FileImage,
        "csv" | "tsv" | "xls" | "xlsx" => IconName::FileSpreadsheet,
        "zip" | "tar" | "gz" | "bz2" | "xz" | "7z" | "rar" | "jar" => IconName::FileArchive,
        "pem" | "key" | "crt" | "cer" => IconName::FileKey,
        "mp3" | "wav" | "ogg" | "flac" | "m4a" => IconName::Music,
        "mp4" | "mov" | "webm" | "mkv" => IconName::Film,
        _ => IconName::File,
    }
}
