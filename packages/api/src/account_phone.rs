//! Phone contact and password-login aliases share one canonical form.
pub fn normalize_phone_number(input: &str) -> Option<String> {
    if input.len() > 100 {
        return None;
    }
    let mut digits = String::with_capacity(16);
    let mut international = false;
    for c in input.trim().chars() {
        match c {
            '+' if digits.is_empty() && !international => international = true,
            '0'..='9' => digits.push(c),
            '۰'..='۹' => digits.push(char::from(b'0' + (c as u32 - '۰' as u32) as u8)),
            '٠'..='٩' => digits.push(char::from(b'0' + (c as u32 - '٠' as u32) as u8)),
            ' ' | '\u{00a0}' | '\u{202f}' | '-' | '(' | ')' | '‐' => {}
            _ => return None,
        }
    }
    if !international {
        if let Some(suffix) = digits.strip_prefix("00") {
            digits = suffix.to_owned();
        } else if digits.len() == 11 && digits.starts_with("09") {
            digits = format!("98{}", &digits[1..]);
        } else {
            return None;
        }
    }
    if !(8..=15).contains(&digits.len()) || digits.starts_with('0') {
        return None;
    }
    if let Some(national) = digits.strip_prefix("98") {
        if national.len() != 10 || national.starts_with('0') {
            return None;
        }
    }
    Some(format!("+{digits}"))
}

#[cfg(test)]
mod tests {
    use super::normalize_phone_number;

    #[test]
    fn canonicalizes_mobile_and_international_forms() {
        for number in [
            "0912 345 6789",
            "+98 (912) 345-6789",
            "۰۹۱۲۳۴۵۶۷۸۹",
            "٠٠٩٨٩١٢٣٤٥٦٧٨٩",
        ] {
            assert_eq!(
                normalize_phone_number(number).as_deref(),
                Some("+989123456789")
            );
        }
        assert_eq!(
            normalize_phone_number("+1 (202) 555-0100").as_deref(),
            Some("+12025550100")
        );
    }

    #[test]
    fn rejects_ambiguous_or_malformed_numbers() {
        for number in [
            "",
            "123456789",
            "+000000000",
            "+989123",
            "+9809123456789",
            "+12025550100 ext 1",
            "++12025550100",
            "+1234567890123456",
            "test@example.test",
        ] {
            assert_eq!(normalize_phone_number(number), None, "{number}");
        }
    }
}
