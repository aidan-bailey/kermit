//! The row parser of an archive's pipe-delimited files.
//!
//! A file has one header line, then one row per line, `|` between fields, an
//! empty field for NULL, and `\n` ending each line (a `\r` is not stripped:
//! it fails the parse where a digit is expected). Lines are numbered from 1,
//! the header being line 1, and every error about a row starts with
//! `{entry}:{line}: `, where `entry` is the archive path of the file
//! (`social-network-sf0.1-merged-fk/Comment.csv`). A malformed input is never
//! skipped (#78).

use {crate::lsqb::schema::Table, anyhow::bail};

/// Checks that `line`, the first line of `entry` without its newline, is the
/// header `table` is expected to have.
pub(crate) fn check_header(entry: &str, table: Table, line: &str) -> anyhow::Result<()> {
    let expected = table.header();
    if line != expected {
        bail!("{entry}: header is {line:?}, expected {expected:?}");
    }
    Ok(())
}

/// Splits `line` (a data row without its newline, number `line_no`) into its
/// `|`-separated fields, which replace the contents of `out`. An empty field
/// is kept as an empty string. The row must have exactly `width` fields.
pub(crate) fn split_row<'a>(
    entry: &str, line_no: u64, line: &'a str, width: usize, out: &mut Vec<&'a str>,
) -> anyhow::Result<()> {
    out.clear();
    out.extend(line.split('|'));
    if out.len() != width {
        bail!("{entry}:{line_no}: {} fields, expected {width}", out.len());
    }
    Ok(())
}

/// Parses the id in column `column`. It must be non-empty and made only of
/// ASCII digits (a sign, a space or a `\r` fails), and fit a `u64`.
pub(crate) fn parse_id(
    entry: &str, line_no: u64, column: &str, field: &str,
) -> anyhow::Result<usize> {
    if field.is_empty() {
        bail!("{entry}:{line_no}: column {column} is empty");
    }
    let digits = field.bytes().all(|byte| byte.is_ascii_digit());
    let id = if digits {
        field
            .parse::<u64>()
            .ok()
            .and_then(|id| usize::try_from(id).ok())
    } else {
        None
    };
    match id {
        | Some(id) => Ok(id),
        | None => bail!("{entry}:{line_no}: column {column} is {field:?}, not an id"),
    }
}

#[cfg(test)]
mod tests {
    use {super::*, crate::lsqb::schema::Table};

    const ENTRY: &str = "social-network-sf0.1-merged-fk/Comment.csv";

    #[test]
    fn every_table_accepts_its_own_header() {
        for table in Table::ALL {
            check_header(ENTRY, table, table.header()).unwrap();
        }
    }

    #[test]
    fn a_different_header_is_refused() {
        let cases = [
            (Table::Person, "id|city", "id|islocatedin_city"),
            (
                Table::Person,
                "id|islocatedin_city\r",
                "id|islocatedin_city",
            ),
            (
                Table::Person,
                "id|islocatedin_city|x",
                "id|islocatedin_city",
            ),
            (Table::Person, "", "id|islocatedin_city"),
            (
                Table::PersonKnowsPerson,
                "id|hasmember_person",
                "person1id|person2id",
            ),
        ];
        for (table, line, expected) in cases {
            let err = check_header(ENTRY, table, line).unwrap_err();
            assert_eq!(
                err.to_string(),
                format!("{ENTRY}: header is {line:?}, expected {expected:?}")
            );
        }
    }

    #[test]
    fn split_row_keeps_empty_fields_and_clears_the_buffer() {
        let mut out = vec!["left", "over", "from", "a", "previous", "row"];
        split_row(ENTRY, 2, "1|2||4|", 5, &mut out).unwrap();
        assert_eq!(out, ["1", "2", "", "4", ""]);
        split_row(ENTRY, 3, "7|8", 2, &mut out).unwrap();
        assert_eq!(out, ["7", "8"]);
    }

    #[test]
    fn a_row_with_the_wrong_field_count_is_refused() {
        let mut out = Vec::new();
        let cases = [
            ("1|2", 3, 2),
            ("1|2|3|4", 3, 4),
            ("", 2, 1),
            ("1", 2, 1),
            ("1|2|", 2, 3),
        ];
        for (line, width, found) in cases {
            let err = split_row(ENTRY, 7, line, width, &mut out).unwrap_err();
            assert_eq!(
                err.to_string(),
                format!("{ENTRY}:7: {found} fields, expected {width}"),
                "{line:?}"
            );
        }
    }

    #[test]
    fn parse_id_reads_digits() {
        assert_eq!(parse_id(ENTRY, 2, "id", "0").unwrap(), 0);
        assert_eq!(parse_id(ENTRY, 2, "id", "00012").unwrap(), 12);
        assert_eq!(
            parse_id(ENTRY, 2, "id", "9223372036854775807").unwrap(),
            i64::MAX as usize
        );
        assert_eq!(
            parse_id(ENTRY, 2, "id", &u64::MAX.to_string()).unwrap() as u64,
            u64::MAX
        );
    }

    #[test]
    fn parse_id_refuses_an_empty_field_and_non_digits() {
        let err = parse_id(ENTRY, 9, "replyof_post", "").unwrap_err();
        assert_eq!(
            err.to_string(),
            format!("{ENTRY}:9: column replyof_post is empty")
        );
        for field in ["12x", "-1", "+1", " 1", "1 ", "1.5", "0x10", "abc"] {
            let err = parse_id(ENTRY, 9, "id", field).unwrap_err();
            assert_eq!(
                err.to_string(),
                format!("{ENTRY}:9: column id is {field:?}, not an id"),
                "{field:?}"
            );
        }
    }

    #[test]
    fn a_carriage_return_is_refused() {
        let err = parse_id(ENTRY, 4, "person2id", "17\r").unwrap_err();
        assert_eq!(
            err.to_string(),
            format!("{ENTRY}:4: column person2id is \"17\\r\", not an id")
        );
    }

    #[test]
    fn a_value_past_u64_max_is_refused() {
        let field = "18446744073709551616";
        let err = parse_id(ENTRY, 5, "id", field).unwrap_err();
        assert_eq!(
            err.to_string(),
            format!("{ENTRY}:5: column id is {field:?}, not an id")
        );
    }
}
