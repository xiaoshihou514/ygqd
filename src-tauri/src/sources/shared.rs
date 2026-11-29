//! 跨源共享工具:percent 解码、UA 常量、HTTP 状态文案、日志摘要截断、
//! 短列表保序去重。(RateGate 已删除:限速闸由 lib.rs 的 niacg_search_gate 承担)

// ── 静态正则/选择器:一律 `std::sync::LazyLock` 静态量,首次使用编译、
// 之后复用(解析热路径每条目都会命中,禁止在函数体内 `Regex::new`) ──

// ── percent 解码(video.rs 手写版迁移,行为等价) ──

/// 简易 percent 解码(%XX 十六进制对;非法序列原样保留)
pub fn percent_decode_simple(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(b) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

// ── 错误文案(IPC 边界:前端直接展示 Err 字符串,须简短中文;
// 调试细节只写 stderr)。传输层错误用 lib.rs 的 `crate::reqwest_error` ──

/// 已拿到响应但状态异常(响应体非预期 JSON/HTML 拦截页等)时的简短中文提示,
/// `site` 为站点显示名(如 "哔咔")
pub fn http_status_error(site: &str, status: reqwest::StatusCode) -> String {
    let code = status.as_u16();
    match code {
        403 => format!("{site}拒绝了访问(403),请稍后重试"),
        404 => format!("{site}内容不存在或已被删除(404)"),
        429 => format!("{site}请求过于频繁,请稍后再试"),
        500..=599 => format!("{site}服务器暂时不可用(HTTP {code}),请稍后重试"),
        _ => format!("{site}请求失败(HTTP {code})"),
    }
}

/// 按字节上限截断且不切断 UTF-8 字符(直接 `&s[..n]` 遇中文会 panic),
/// 用于日志里的响应体摘要
pub fn snippet(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

// ── 列表工具 ──

/// 保序去重(标签/作者等短列表:线性查找,免去 HashSet 的逐项克隆)
pub fn dedup_in_order(items: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for item in items {
        if !out.contains(&item) {
            out.push(item);
        }
    }
    out
}

// ── UA/指纹常量集中 ──

/// fs1 直连 UA(Jable 系,通用移动 Chrome)
pub const FS1_UA: &str =
    "Mozilla/5.0 (Linux; Android 13) AppleWebKit/537.36 Chrome/120 Mobile Safari/537.36";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_decode_basic_and_invalid() {
        assert_eq!(percent_decode_simple("%E7%80%AC%E6%88%B8"), "瀬戸");
        assert_eq!(percent_decode_simple("plain"), "plain");
        assert_eq!(percent_decode_simple("%zz"), "%zz");
        assert_eq!(percent_decode_simple("%4"), "%4");
    }

    #[test]
    fn snippet_respects_char_boundary() {
        assert_eq!(snippet("abc", 10), "abc");
        assert_eq!(snippet("abcdef", 3), "abc");
        // "哔" 占 3 字节,上限 4 时只能保留 1 个完整字符
        assert_eq!(snippet("哔咔", 4), "哔");
        assert_eq!(snippet("哔咔", 2), "");
    }

    #[test]
    fn dedup_keeps_first_occurrence_order() {
        let input = ["b", "a", "b", "c", "a"].map(String::from);
        assert_eq!(dedup_in_order(input), vec!["b", "a", "c"]);
    }

    #[test]
    fn status_errors_are_concise_chinese() {
        use reqwest::StatusCode;
        assert_eq!(
            http_status_error("哔咔", StatusCode::BAD_GATEWAY),
            "哔咔服务器暂时不可用(HTTP 502),请稍后重试"
        );
        assert_eq!(
            http_status_error("niacg", StatusCode::IM_A_TEAPOT),
            "niacg请求失败(HTTP 418)"
        );
    }
}

// ── 漫画作者归一(niacg/bika 统一口径) ──

/// 从标题开头的方括号取作者:`[作者 (别名/社团)]作品名` → `作者`,`[作者]作品名` → `作者`。
/// 允许前置活动标记如 `(C99) [作者] …`;也接受全角 `【】`/`（）`。取不到返回 None。
pub fn author_from_title(title: &str) -> Option<String> {
    let mut s = title.trim_start();
    // 跳过前置的 (C99) / （同人誌） 之类括号组
    while let Some(rest) = s.strip_prefix('(').or_else(|| s.strip_prefix('（')) {
        let end = rest.find([')', '）'])?;
        s = rest[end..].trim_start_matches([')', '）']).trim_start();
    }
    let (inner, _) = s
        .strip_prefix('[')
        .and_then(|r| r.split_once(']'))
        .or_else(|| s.strip_prefix('【').and_then(|r| r.split_once('】')))?;
    let name = inner.split(['(', '（']).next().unwrap_or("").trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// 去掉作者名尾部的别名/社团括号:`xxx (yyy)`、`xxx（yyy）` → `xxx`。
/// bika 原生 author 字段也可能是这种形态,因此上游兜底同样要归一。
/// 支持多层尾括号;`, ` 连接的多作者逐个处理;括号内容占满整名时保留原样。
pub fn normalize_author(name: &str) -> String {
    name.split(", ")
        .map(strip_trailing_alias)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

/// 剥离字符串末尾成对的 `(...)` / `（...）`;从尾部向前配对,支持嵌套。
fn strip_trailing_alias(part: &str) -> &str {
    let mut s = part.trim();
    loop {
        if !matches!(s.chars().last(), Some(')' | '）')) {
            break;
        }
        let mut depth = 0usize;
        let mut open = None;
        for (idx, ch) in s.char_indices().rev() {
            match ch {
                ')' | '）' => depth += 1,
                '(' | '（' => {
                    if depth == 0 {
                        break;
                    }
                    depth -= 1;
                    if depth == 0 {
                        open = Some(idx);
                        break;
                    }
                }
                _ => {}
            }
        }
        let Some(idx) = open else { break };
        let head = s[..idx].trim_end();
        // 整个名字就是括号内容(如 "(xxx)")时没有可保留的前缀,原样返回
        if head.is_empty() {
            break;
        }
        s = head;
    }
    s
}

/// 统一作者:优先标题里的原文名(上游 author 字段常为拉丁化/罗马音),取不到再用上游字段。
/// 两条路径最终都剥离 `xxx (yyy)` 形态的别名括号。
pub fn comic_author(title: &str, upstream: &str) -> String {
    match author_from_title(title) {
        Some(name) => normalize_author(&name),
        None => normalize_author(upstream),
    }
}

#[cfg(test)]
mod author_tests {
    use super::*;

    #[test]
    fn extracts_author_from_title_brackets() {
        let cases = [
            ("[ほげ (Hoge)] 作品名", Some("ほげ")),
            ("[ほげ(Hoge)]作品名", Some("ほげ")),
            ("[作者]作品名", Some("作者")),
            (
                "(C99) [サークル (作者)] タイトル [中国翻訳]",
                Some("サークル"),
            ),
            ("【作者（别名）】作品", Some("作者")),
            ("  [ 作者 ] 作品", Some("作者")),
            ("作品名 [中国翻訳]", None),
            ("[(Hoge)] 作品", None),
            ("(C99 未闭合 [作者] 作品", None),
            ("", None),
        ];
        for (title, want) in cases {
            assert_eq!(author_from_title(title).as_deref(), want, "{title}");
        }
    }

    #[test]
    fn falls_back_to_upstream_author() {
        assert_eq!(comic_author("[ほげ (Hoge)] 作品", "Hoge"), "ほげ");
        assert_eq!(comic_author("无方括号标题", " Hoge "), "Hoge");
        assert_eq!(comic_author("无方括号标题", ""), "");
    }

    #[test]
    fn strips_trailing_alias_from_author() {
        let cases = [
            ("xxx (yyy)", "xxx"),
            ("xxx（yyy）", "xxx"),
            ("xxx (yyy) (zzz)", "xxx"),
            ("xxx（yyy (zzz)）", "xxx"),
            (" xxx (yyy) ", "xxx"),
            ("xxx", "xxx"),
            // 整个名字都在括号里时保留原样,避免归一成空串
            ("(yyy)", "(yyy)"),
            // niacg 详情页多作者以 ", " 连接
            ("a (b), c (d)", "a, c"),
        ];
        for (input, want) in cases {
            assert_eq!(normalize_author(input), want, "{input}");
        }
    }

    #[test]
    fn upstream_alias_is_normalized_for_bika_native_author() {
        // bika 原生 author 常形如 "作者(罗马音)"
        assert_eq!(comic_author("无方括号标题", "作者(作者)"), "作者");
        assert_eq!(
            comic_author("[标题内作者] 作品", "作者(作者)"),
            "标题内作者"
        );
    }
}
