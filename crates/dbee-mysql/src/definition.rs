//! Reads the definition of a column from `SHOW CREATE TABLE`.
//!
//! MySQL only changes the comment of a column by defining it again, and
//! whatever is left out is lost. So the definition is taken as the server
//! writes it instead of being put together from the catalog.

/// The definition of `column` in `create`, without its name and comment. `None`
/// if it is not there or cannot be repeated exactly.
pub(crate) fn column_definition(create: &str, column: &str) -> Option<String> {
    let name = format!("`{}`", column.replace('`', "``"));
    let definition = items(create)?.into_iter().find_map(|item| {
        // Keys and constraints start with a word.
        item.trim_start().strip_prefix(&name)?.strip_prefix(' ')
    })?;
    without_comment(definition)
}

// What is between the outer parentheses, separated by its commas.
fn items(create: &str) -> Option<Vec<&str>> {
    let mut found = Vec::new();
    let (mut depth, mut start, mut at) = (0_usize, 0, 0);
    while let Some(&byte) = create.as_bytes().get(at) {
        match byte {
            b'\'' | b'`' => {
                at = after_quoted(create, at)?;
                continue;
            }
            b'(' => {
                depth += 1;
                if depth == 1 {
                    start = at + 1;
                }
            }
            b')' if depth == 1 => {
                found.push(&create[start..at]);
                return Some(found);
            }
            b')' => depth = depth.checked_sub(1)?,
            b',' if depth == 1 => {
                found.push(&create[start..at]);
                start = at + 1;
            }
            _ => {}
        }
        at += 1;
    }
    None
}

fn without_comment(definition: &str) -> Option<String> {
    const COMMENT: &str = " COMMENT ";
    let bytes = definition.as_bytes();
    let (mut depth, mut at) = (0_usize, 0);
    let mut comment = None;
    while let Some(&byte) = bytes.get(at) {
        match byte {
            b'\'' | b'`' => {
                let end = after_quoted(definition, at)?;
                if byte == b'\'' && misread(&definition[..at], &definition[at..end]) {
                    return None;
                }
                if depth == 0 && definition[..at].ends_with(COMMENT) {
                    comment = Some((at - COMMENT.len(), end));
                }
                at = end;
                continue;
            }
            b'(' => depth += 1,
            b')' => depth = depth.checked_sub(1)?,
            _ => {}
        }
        at += 1;
    }
    Some(match comment {
        Some((start, end)) => format!("{}{}", &definition[..start], &definition[end..]),
        None => definition.to_owned(),
    })
}

// Everything travels as UTF-8, so a text marked as another character set, such
// as `_latin1'é'`, would come back as other characters.
fn misread(before: &str, text: &str) -> bool {
    let word = before
        .rsplit(|letter: char| !letter.is_ascii_alphanumeric() && letter != '_')
        .next()
        .unwrap_or_default();
    word.starts_with('_') && !word.starts_with("_utf8") && !text.is_ascii()
}

// Where the quoted text that starts at `start` ends.
fn after_quoted(text: &str, start: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let quote = *bytes.get(start)?;
    let mut at = start + 1;
    loop {
        let byte = *bytes.get(at)?;
        if byte == b'\\' && quote == b'\'' {
            at += 2;
        } else if byte != quote {
            at += 1;
        } else if bytes.get(at + 1) == Some(&quote) {
            at += 2;
        } else {
            return Some(at + 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::column_definition;

    // As MySQL 8.4 writes it.
    const CREATE: &str = r"CREATE TABLE `odd(``name` (
  `id` int unsigned NOT NULL AUTO_INCREMENT,
  `odd``,'name` varchar(20) COLLATE latin1_bin NOT NULL DEFAULT 'a''b\\c, COMMENT ''x''' COMMENT 'old, ''x''\nline',
  `v` int GENERATED ALWAYS AS (length(_latin1'COMMENT \'z\'')) VIRTUAL NOT NULL,
  `e` enum('a','b,c)') DEFAULT 'a',
  `inv` int DEFAULT NULL /*!80023 INVISIBLE */ COMMENT 'hid',
  `bad` int GENERATED ALWAYS AS (length(_latin1'é')) VIRTUAL,
  `good` int GENERATED ALWAYS AS (length(_utf8mb4'é')) VIRTUAL,
  PRIMARY KEY (`id`),
  KEY `k` (`e`) COMMENT 'index'
) ENGINE=InnoDB COMMENT='table'";

    #[test]
    fn definitions_are_kept_as_the_server_writes_them() {
        for (column, expected) in [
            ("id", Some("int unsigned NOT NULL AUTO_INCREMENT")),
            (
                "odd`,'name",
                Some(r"varchar(20) COLLATE latin1_bin NOT NULL DEFAULT 'a''b\\c, COMMENT ''x'''"),
            ),
            (
                "v",
                Some(r"int GENERATED ALWAYS AS (length(_latin1'COMMENT \'z\'')) VIRTUAL NOT NULL"),
            ),
            ("e", Some("enum('a','b,c)') DEFAULT 'a'")),
            ("inv", Some("int DEFAULT NULL /*!80023 INVISIBLE */")),
            ("bad", None),
            (
                "good",
                Some("int GENERATED ALWAYS AS (length(_utf8mb4'é')) VIRTUAL"),
            ),
            ("k", None),
            ("missing", None),
        ] {
            let found = column_definition(CREATE, column);
            assert_eq!(found.as_deref(), expected, "{column}");
        }
        assert_eq!(column_definition("CREATE TABLE `t` (`a` int", "a"), None);
    }
}
