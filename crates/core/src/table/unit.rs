const SEPARATORS: [char; 4] = ['.', ' ', '*', '/'];
const SUPERSCRIPTS: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];

pub fn readable_unit(unit: &str) -> String {
    let trimmed = unit.trim();

    expression(trimmed).unwrap_or_else(|| trimmed.to_string())
}

fn expression(text: &str) -> Option<String> {
    if let Some(inner) = text
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
    {
        return Some(format!("[{}]", expression(inner)?));
    }

    if let Some((function, inner)) = text.strip_suffix(')').and_then(|rest| rest.split_once('('))
        && !function.is_empty()
        && function.chars().all(char::is_alphabetic)
    {
        return Some(format!("{function}({})", expression(inner)?));
    }

    let mut over = Vec::new();
    let mut under = Vec::new();
    let mut rest = text;

    loop {
        let (name, power, after) = term(rest)?;
        let power = if text[..text.len() - rest.len()].ends_with('/') {
            -power
        } else {
            power
        };

        if power > 0 {
            over.push((name, power));
        } else {
            under.push((name, -power));
        }

        if after.is_empty() {
            break;
        }
        rest = separator(after)?;
    }

    Some(joined(&over, &under))
}

fn term(text: &str) -> Option<(&str, i32, &str)> {
    let (name, rest) = match text.strip_prefix('\'') {
        Some(quoted) => {
            let (name, rest) = quoted.split_once('\'')?;
            (name, rest)
        }
        None => {
            let end = text.find(|c: char| !is_name(c)).unwrap_or(text.len());
            (&text[..end], &text[end..])
        }
    };

    if name.is_empty() || name.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }

    let (power, rest) = exponent(rest)?;

    Some((name, power, rest))
}

fn is_name(c: char) -> bool {
    !(SEPARATORS.contains(&c) || c.is_ascii_digit() || "+-()^[]'".contains(c))
}

fn exponent(text: &str) -> Option<(i32, &str)> {
    let marked = text.strip_prefix("**").or_else(|| text.strip_prefix('^'));

    let Some(marked) = marked else {
        if text.starts_with(|c: char| c.is_ascii_digit() || c == '+' || c == '-') {
            return integer(text);
        }

        return Some((1, text));
    };

    match marked.strip_prefix('(') {
        Some(inside) => {
            let (power, rest) = integer(inside)?;
            Some((power, rest.strip_prefix(')')?))
        }
        None => integer(marked),
    }
}

fn integer(text: &str) -> Option<(i32, &str)> {
    let signed = text.starts_with(['+', '-']) as usize;
    let end = signed
        + text[signed..]
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(text.len() - signed);
    let power: i32 = text[..end].parse().ok()?;

    (power != 0).then_some((power, &text[end..]))
}

fn separator(text: &str) -> Option<&str> {
    if text.starts_with("**") {
        return None;
    }

    let rest = text.strip_prefix(SEPARATORS)?;

    (!rest.is_empty()).then_some(rest)
}

fn joined(over: &[(&str, i32)], under: &[(&str, i32)]) -> String {
    let product = |terms: &[(&str, i32)]| {
        terms
            .iter()
            .map(|&(name, power)| format!("{name}{}", superscript(power)))
            .collect::<Vec<_>>()
            .join("·")
    };
    let numerator = if over.is_empty() {
        "1".to_string()
    } else {
        product(over)
    };

    match under.len() {
        0 => numerator,
        1 => format!("{numerator}/{}", product(under)),
        _ => format!("{numerator}/({})", product(under)),
    }
}

fn superscript(power: i32) -> String {
    if power == 1 {
        return String::new();
    }

    power
        .to_string()
        .chars()
        .filter_map(|c| c.to_digit(10))
        .map(|digit| SUPERSCRIPTS[digit as usize])
        .collect()
}
