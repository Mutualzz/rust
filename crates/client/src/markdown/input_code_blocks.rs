#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputCodeLineKind {
    FenceOpen,
    FenceClose,
    Code,
}

fn fence_language(line: &str) -> Option<&str> {
    let rest = line.trim().strip_prefix("```")?.trim();
    rest.chars()
        .all(|character| character.is_alphanumeric() || "_+#.-".contains(character))
        .then_some(rest)
}

pub fn input_code_line_kinds(text: &str) -> Vec<Option<InputCodeLineKind>> {
    let mut open = false;
    text.split('\n')
        .map(|line| {
            let fence = fence_language(line);
            if open {
                if fence == Some("") {
                    open = false;
                    Some(InputCodeLineKind::FenceClose)
                } else {
                    Some(InputCodeLineKind::Code)
                }
            } else if fence.is_some() {
                open = true;
                Some(InputCodeLineKind::FenceOpen)
            } else {
                None
            }
        })
        .collect()
}

pub fn is_line_inside_code_block(text: &str, offset: usize) -> bool {
    let offset = offset.min(text.len());
    let line_index = text[..offset].matches('\n').count();
    matches!(
        input_code_line_kinds(text)
            .get(line_index)
            .copied()
            .flatten(),
        Some(InputCodeLineKind::FenceOpen | InputCodeLineKind::Code)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_lines_like_the_composer() {
        let text = "hi\n```rust\nlet x = 1;\n```\nafter\n  ``` js \nopen";
        assert_eq!(
            input_code_line_kinds(text),
            vec![
                None,
                Some(InputCodeLineKind::FenceOpen),
                Some(InputCodeLineKind::Code),
                Some(InputCodeLineKind::FenceClose),
                None,
                Some(InputCodeLineKind::FenceOpen),
                Some(InputCodeLineKind::Code),
            ]
        );
        assert!(!is_line_inside_code_block(text, 1));
        assert!(is_line_inside_code_block(text, 5));
        assert!(is_line_inside_code_block(text, text.find("let").unwrap()));
        assert!(!is_line_inside_code_block(
            text,
            text.find("after").unwrap()
        ));
        assert!(is_line_inside_code_block(text, text.len()));
        assert!(!is_line_inside_code_block("```not a fence!", 3));
    }
}
