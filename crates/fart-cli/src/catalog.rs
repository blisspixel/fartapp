use std::ffi::OsStr;

struct Row {
    command: &'static str,
    home: &'static str,
    example: &'static str,
}

fn rows() -> Vec<Row> {
    include_str!("../../../internal/cli/parity.tsv")
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                return None;
            }
            let mut parts = line.split('\t');
            Some(Row {
                command: parts.next()?,
                home: parts.next()?,
                example: parts.next()?,
            })
        })
        .collect()
}

pub(super) fn go_oracle_hint(command: &OsStr) -> Option<String> {
    let command = command.to_str()?;
    rows()
        .into_iter()
        .find(|row| row.command == command && row.home == "go")
        .map(|row| {
            format!(
                "'{}' is available in the Go oracle CLI: {}\n",
                row.command, row.example
            )
        })
}

pub(super) fn looks_like_intensity(token: &str) -> bool {
    let mut has_digit = false;
    for ch in token.chars() {
        if ch.is_numeric() {
            has_digit = true;
        } else if !matches!(ch, '+' | '-' | '.' | ' ' | '\t') {
            return false;
        }
    }
    has_digit
}

pub(super) fn suggest_command(unknown: &str) -> Option<&'static str> {
    if unknown.is_empty() || unknown.starts_with('-') || unknown.len() > 32 {
        return None;
    }
    let mut best: Option<(&'static str, usize)> = None;
    for row in rows() {
        let d = edit_distance(unknown, row.command);
        if d <= 2 && best.is_none_or(|(_, bd)| d < bd) {
            best = Some((row.command, d));
        }
    }
    best.map(|(cmd, _)| cmd)
}

fn edit_distance(a: &str, b: &str) -> usize {
    let av: Vec<char> = a.chars().collect();
    let bv: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=bv.len()).collect();
    let mut curr = vec![0usize; bv.len() + 1];
    for (i, &ac) in av.iter().enumerate() {
        curr[0] = i + 1;
        for (j, &bc) in bv.iter().enumerate() {
            let cost = usize::from(ac != bc);
            curr[j + 1] = (prev[j + 1] + 1).min(curr[j] + 1).min(prev[j] + cost);
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[bv.len()]
}
