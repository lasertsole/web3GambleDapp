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
    let payload = value.trim();
    if payload.is_empty() {
        // 空 payload 时不能留下尾逗号，否则生成非法 JSON `{"ok":true,}`。
        "{\"ok\":true}".to_string()
    } else {
        format!("{{\"ok\":true,{}}}", payload)
    }
}

pub fn json_error(code: &str, msg: &str) -> String {
    format!(
        "{{\"ok\":false,\"error\":{{\"code\":\"{}\",\"msg\":\"{}\"}}}}",
        code.replace('"', "\\\""),
        msg.replace('"', "\\\"")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 极简 JSON 语法校验器（只为测试服务，不引入 serde 依赖）。
    /// 会拒绝尾逗号、空 key、缺值等非法结构。
    struct Parser<'a> {
        s: &'a [u8],
        i: usize,
    }

    impl<'a> Parser<'a> {
        fn new(text: &'a str) -> Self {
            Parser {
                s: text.as_bytes(),
                i: 0,
            }
        }

        fn ws(&mut self) {
            while self.i < self.s.len() && matches!(self.s[self.i], b' ' | b'\t' | b'\n' | b'\r') {
                self.i += 1;
            }
        }

        fn peek(&self) -> Option<u8> {
            self.s.get(self.i).copied()
        }

        fn lit(&mut self, l: &[u8]) -> Result<(), ()> {
            if self.s[self.i..].starts_with(l) {
                self.i += l.len();
                Ok(())
            } else {
                Err(())
            }
        }

        fn value(&mut self) -> Result<(), ()> {
            self.ws();
            match self.peek().ok_or(())? {
                b'{' => self.object(),
                b'[' => self.array(),
                b'"' => self.string(),
                b't' => self.lit(b"true"),
                b'f' => self.lit(b"false"),
                b'n' => self.lit(b"null"),
                b'-' | b'0'..=b'9' => self.number(),
                _ => Err(()),
            }
        }

        fn object(&mut self) -> Result<(), ()> {
            self.i += 1; // '{'
            self.ws();
            if self.peek() == Some(b'}') {
                self.i += 1;
                return Ok(());
            }
            loop {
                self.ws();
                // 尾逗号会走到这里，下一次循环找不到 `"`，于是报错。
                if self.peek() != Some(b'"') {
                    return Err(());
                }
                self.string()?;
                self.ws();
                if self.peek() != Some(b':') {
                    return Err(());
                }
                self.i += 1;
                self.value()?;
                self.ws();
                match self.peek() {
                    Some(b',') => self.i += 1,
                    Some(b'}') => {
                        self.i += 1;
                        return Ok(());
                    }
                    _ => return Err(()),
                }
            }
        }

        fn array(&mut self) -> Result<(), ()> {
            self.i += 1; // '['
            self.ws();
            if self.peek() == Some(b']') {
                self.i += 1;
                return Ok(());
            }
            loop {
                self.value()?;
                self.ws();
                match self.peek() {
                    Some(b',') => self.i += 1,
                    Some(b']') => {
                        self.i += 1;
                        return Ok(());
                    }
                    _ => return Err(()),
                }
            }
        }

        fn string(&mut self) -> Result<(), ()> {
            self.i += 1; // '"'
            while let Some(c) = self.peek() {
                match c {
                    b'\\' => {
                        self.i += 2;
                    }
                    b'"' => {
                        self.i += 1;
                        return Ok(());
                    }
                    0x00..=0x1f => return Err(()),
                    _ => self.i += 1,
                }
            }
            Err(())
        }

        fn number(&mut self) -> Result<(), ()> {
            if self.peek() == Some(b'-') {
                self.i += 1;
            }
            let start = self.i;
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.i += 1;
            }
            if self.i == start {
                return Err(());
            }
            if matches!(self.peek(), Some(b'.')) {
                self.i += 1;
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.i += 1;
                }
            }
            if matches!(self.peek(), Some(b'e') | Some(b'E')) {
                self.i += 1;
                if matches!(self.peek(), Some(b'+') | Some(b'-')) {
                    self.i += 1;
                }
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.i += 1;
                }
            }
            Ok(())
        }
    }

    fn assert_valid_json(text: &str) {
        let mut parser = Parser::new(text);
        parser
            .value()
            .unwrap_or_else(|_| panic!("不是合法 JSON: {text}"));
        parser.ws();
        assert_eq!(parser.i, text.len(), "JSON 之后存在多余内容: {text}");
    }

    #[test]
    fn json_ok_with_empty_payload_is_valid_json() {
        let body = json_ok("");
        assert_eq!(body, "{\"ok\":true}");
        assert!(!body.contains(",}"), "不能出现尾逗号: {body}");
        assert_valid_json(&body);
    }

    #[test]
    fn json_ok_ignores_whitespace_only_payload() {
        let body = json_ok("   ");
        assert_eq!(body, "{\"ok\":true}");
        assert_valid_json(&body);
    }

    #[test]
    fn json_ok_with_payload_remains_valid_json() {
        let body = json_ok("\"room_id\":\"abc\"");
        assert_eq!(body, "{\"ok\":true,\"room_id\":\"abc\"}");
        assert_valid_json(&body);
    }

    #[test]
    fn json_error_is_valid_json() {
        let body = json_error("BAD_JSON", "say \"hi\"");
        assert_valid_json(&body);
    }
}
