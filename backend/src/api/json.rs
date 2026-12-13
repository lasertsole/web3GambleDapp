/// 极简 JSON 字段提取：够用即可，不引入 serde 依赖。
pub fn string_field(body: &str, key: &str) -> Option<String> {
    let needle = format!("\"{}\"", key);
    let start = body.find(&needle)? + needle.len();
    let rest = &body[start..];
    let colon = rest.find(':')?;
    let rest = rest[colon + 1..].trim_start();
    if !rest.starts_with('"') {
        return None;
    }
    let chars: Vec<char> = rest.chars().collect();
    let mut value = String::new();
    let mut escaped = false;
    for &ch in chars.iter().skip(1) {
        if escaped {
            value.push(match ch {
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                other => other,
            });
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            return Some(value);
        } else {
            value.push(ch);
        }
    }
    None
}

pub fn u32_field(body: &str, key: &str) -> Option<u32> {
    let needle = format!("\"{}\"", key);
    let start = body.find(&needle)? + needle.len();
    let rest = &body[start..];
    let colon = rest.find(':')?;
    let rest = rest[colon + 1..].trim_start();
    let digits: String = rest
        .chars()
        .skip_while(|c| c.is_whitespace())
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().ok()
}

pub fn json_ok(value: &str) -> String {
    format!("{{\"ok\":true,{}}}", value)
}

pub fn json_error(code: &str, msg: &str) -> String {
    format!(
        "{{\"ok\":false,\"error\":{{\"code\":\"{}\",\"msg\":\"{}\"}}}}",
        code.replace('"', "\\\""),
        msg.replace('"', "\\\"")
    )
}
