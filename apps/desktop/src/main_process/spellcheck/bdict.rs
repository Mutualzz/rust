const SIGNATURE: &[u8] = b"BDic";
const SUPPORTED_MAJOR_VERSION: u16 = 2;
const AFF_OFFSET_FIELD: usize = 8;
const DIC_OFFSET_FIELD: usize = 12;
const UNUSED_FIRST_AFFIX: u16 = 0x1FFF;
const AFFIX_LIST_END: u16 = 0xFFFF;
const MAX_WORD_BYTES: usize = 512;
const UNUSED_FLAG_NUMBER: u16 = 65_000;
const FLAG_SETTING: &str = "FLAG ";
const IGNORED_SETTINGS: [&str; 4] = ["SET ", "AM ", "FIRST ", "REP\t"];

pub struct HunspellSource {
    pub aff: String,
    pub dic: String,
}

struct Reader<'data> {
    data: &'data [u8],
}

impl<'data> Reader<'data> {
    fn byte(&self, offset: usize) -> Option<u8> {
        self.data.get(offset).copied()
    }

    fn short(&self, offset: usize) -> Option<u16> {
        let bytes = self.data.get(offset..offset.checked_add(2)?)?;
        Some(u16::from_le_bytes(bytes.try_into().ok()?))
    }

    fn long(&self, offset: usize) -> Option<usize> {
        let bytes = self.data.get(offset..offset.checked_add(4)?)?;
        usize::try_from(u32::from_le_bytes(bytes.try_into().ok()?)).ok()
    }

    fn bytes_until_null(&self, offset: usize) -> Option<&'data [u8]> {
        let rest = self.data.get(offset..)?;
        let length = rest.iter().position(|byte| *byte == 0)?;
        rest.get(..length)
    }

    fn rows(&self, mut offset: usize) -> Option<Vec<&'data [u8]>> {
        let mut rows = Vec::new();
        loop {
            let row = self.bytes_until_null(offset)?;
            if row.is_empty() {
                return Some(rows);
            }
            rows.push(row);
            offset += row.len() + 1;
        }
    }

    fn visit(
        &self,
        offset: usize,
        word: &mut Vec<u8>,
        entries: &mut Vec<(String, u16)>,
    ) -> Option<()> {
        if word.len() > MAX_WORD_BYTES {
            return None;
        }
        let id = self.byte(offset)?;
        if id & 0x80 == 0 {
            return self.visit_leaf(offset, id, word, entries);
        }
        if id & 0xE0 == 0xE0 {
            let is_wide = id & 0xF0 == 0xF0;
            let count = usize::from(id & 0x0F);
            let entry_size = if is_wide { 3 } else { 2 };
            let children = offset + 1 + count * entry_size;
            for index in 0..count {
                let entry = offset + 1 + index * entry_size;
                let distance = if is_wide {
                    usize::from(self.short(entry + 1)?)
                } else {
                    usize::from(self.byte(entry + 1)?)
                };
                self.visit_child(self.byte(entry)?, children + distance, word, entries)?;
            }
            return Some(());
        }
        if id & 0xFC != 0xC0 {
            return None;
        }
        let is_wide = id & 0xFE == 0xC2;
        let has_end_entry = id & 0xFD == 0xC1;
        let first = self.byte(offset + 1)?;
        let count = self.byte(offset + 2)?;
        let entry_size = if is_wide { 4 } else { 2 };
        let mut table = offset + 3;
        let child_at = |entry: usize| -> Option<Option<usize>> {
            let distance = if is_wide {
                self.long(entry)?
            } else {
                usize::from(self.short(entry)?)
            };
            let base = if is_wide { 0 } else { offset };
            Some((distance != 0).then(|| base + distance))
        };
        if has_end_entry {
            if let Some(child) = child_at(table)? {
                self.visit_child(0, child, word, entries)?;
            }
            table += entry_size;
        }
        for index in 0..count {
            if let Some(child) = child_at(table + usize::from(index) * entry_size)? {
                self.visit_child(first.wrapping_add(index), child, word, entries)?;
            }
        }
        Some(())
    }

    fn visit_child(
        &self,
        character: u8,
        offset: usize,
        word: &mut Vec<u8>,
        entries: &mut Vec<(String, u16)>,
    ) -> Option<()> {
        if character == 0 {
            return self.visit(offset, word, entries);
        }
        word.push(character);
        self.visit(offset, word, entries)?;
        word.pop();
        Some(())
    }

    fn visit_leaf(
        &self,
        offset: usize,
        id: u8,
        word: &[u8],
        entries: &mut Vec<(String, u16)>,
    ) -> Option<()> {
        let first_affix = u16::from(id & 0x1F) << 8 | u16::from(self.byte(offset + 1)?);
        let mut position = offset + 2;
        let mut bytes = word.to_vec();
        if id & 0x40 != 0 {
            let ending = self.bytes_until_null(position)?;
            bytes.extend_from_slice(ending);
            position += ending.len() + 1;
        }
        let text = String::from_utf8(bytes).ok()?;
        if first_affix != UNUSED_FIRST_AFFIX {
            entries.push((text.clone(), first_affix));
        }
        if id & 0x20 != 0 {
            loop {
                let affix = self.short(position)?;
                if affix == AFFIX_LIST_END {
                    break;
                }
                entries.push((text.clone(), affix));
                position += 2;
            }
        }
        Some(())
    }
}

fn one_char_per_byte(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| char::from(*byte)).collect()
}

fn text(bytes: &[u8]) -> String {
    std::str::from_utf8(bytes).map_or_else(|_error| one_char_per_byte(bytes), str::to_owned)
}

fn rule_text(rule: &[u8]) -> String {
    let mut fields = rule.splitn(3, |byte| *byte == b' ');
    let (Some(kind), Some(flag), Some(rest)) = (fields.next(), fields.next(), fields.next()) else {
        return text(rule);
    };
    format!("{} {} {}", text(kind), one_char_per_byte(flag), text(rest))
}

fn group_text(group: &[u8], flags_are_numbers: bool) -> String {
    let group = one_char_per_byte(group);
    let is_number_list = |flags: &str| {
        !flags.is_empty()
            && flags
                .split(',')
                .all(|flag| flag.parse::<u16>().is_ok_and(|flag| flag > 0))
    };
    match group.strip_prefix("AF ") {
        Some(flags) if flags_are_numbers && !is_number_list(flags.trim()) => {
            format!("AF {UNUSED_FLAG_NUMBER}")
        }
        _ => group,
    }
}

pub fn read(data: &[u8]) -> Option<HunspellSource> {
    let reader = Reader { data };
    if !data.starts_with(SIGNATURE) || reader.short(SIGNATURE.len())? != SUPPORTED_MAJOR_VERSION {
        return None;
    }
    let aff_offset = reader.long(AFF_OFFSET_FIELD)?;
    let dic_offset = reader.long(DIC_OFFSET_FIELD)?;
    let groups = reader.rows(reader.long(aff_offset)?)?;
    let rules = reader.rows(reader.long(aff_offset + 4)?)?;
    let replacements = reader.rows(reader.long(aff_offset + 8)?)?;
    let other = reader.rows(reader.long(aff_offset + 12)?)?;

    let settings: Vec<String> = other
        .into_iter()
        .map(text)
        .filter(|line| {
            !IGNORED_SETTINGS
                .iter()
                .any(|ignored| line.starts_with(ignored))
        })
        .collect();
    let flag_line = settings
        .iter()
        .find(|line| line.starts_with(FLAG_SETTING))
        .cloned();
    let flags_are_numbers = flag_line.as_deref() == Some("FLAG num");
    let mut aff = format!(
        "SET UTF-8\n{}\n",
        flag_line.as_deref().unwrap_or("FLAG UTF-8")
    );
    let settings = settings
        .into_iter()
        .filter(|line| !line.starts_with(FLAG_SETTING));
    let groups = groups
        .into_iter()
        .enumerate()
        .map(|(index, group)| group_text(group, flags_are_numbers && index > 0));
    for line in settings.chain(groups) {
        aff.push_str(&line);
        aff.push('\n');
    }
    if !replacements.is_empty() {
        aff.push_str(&format!("REP {}\n", replacements.len() / 2));
        for [wrong, right] in replacements.as_chunks::<2>().0 {
            let wrong = text(wrong).replace(' ', "_");
            let right = text(right).replace(' ', "_");
            aff.push_str(&format!("REP {wrong} {right}\n"));
        }
    }
    for rule in rules {
        aff.push_str(&rule_text(rule));
        aff.push('\n');
    }

    let mut entries = Vec::new();
    reader.visit(dic_offset, &mut Vec::new(), &mut entries)?;
    let mut dic = format!("{}\n", entries.len());
    for (word, affix) in entries {
        dic.push_str(&word.replace('/', "\\/"));
        if affix != 0 {
            dic.push_str(&format!("/{affix}"));
        }
        dic.push('\n');
    }
    Some(HunspellSource { aff, dic })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dictionary() -> Vec<u8> {
        let groups = b"AF 1\0AF A\0\0";
        let rules = b"SFX A Y 1\0SFX A 0 s .\0\0";
        let replacements = b"alot\0a lot\0\0";
        let other = b"TRY esia\0\0";
        let trie: &[u8] = &[
            0xE2, b'a', 0, b'b', 7, 0x40, 1, b'p', b'p', b'l', b'e', 0, 0x00, 0x00,
        ];
        let aff_offset = 32;
        let groups_offset = aff_offset + 16;
        let rules_offset = groups_offset + groups.len();
        let replacements_offset = rules_offset + rules.len();
        let other_offset = replacements_offset + replacements.len();
        let dic_offset = other_offset + other.len();
        let mut data = b"BDic".to_vec();
        data.extend([2, 0, 0, 0]);
        data.extend((aff_offset as u32).to_le_bytes());
        data.extend((dic_offset as u32).to_le_bytes());
        data.extend([0; 16]);
        for offset in [
            groups_offset,
            rules_offset,
            replacements_offset,
            other_offset,
        ] {
            data.extend((offset as u32).to_le_bytes());
        }
        for part in [&groups[..], rules, replacements, other, trie] {
            data.extend(part);
        }
        data
    }

    #[test]
    fn a_binary_dictionary_becomes_hunspell_text() {
        let source = read(&dictionary()).expect("dictionary");
        assert_eq!(
            source.aff,
            "SET UTF-8\nFLAG UTF-8\nTRY esia\nAF 1\nAF A\nREP 1\nREP alot a_lot\nSFX A Y 1\nSFX A 0 s .\n"
        );
        assert_eq!(source.dic, "2\napple/1\nb\n");
    }

    #[test]
    fn flags_keep_one_character_per_byte() {
        assert_eq!(group_text(b"AF R\xc0\x81", false), "AF R\u{c0}\u{81}");
        assert_eq!(
            rule_text("SFX \u{0} 0 \u{e1}n .".as_bytes()),
            "SFX \u{0} 0 \u{e1}n ."
        );
        assert_eq!(rule_text(b"SFX \xc0 Y 4"), "SFX \u{c0} Y 4");
        assert_eq!(group_text(b"AF 10,20", true), "AF 10,20");
        assert_eq!(group_text(b"AF persoal", true), "AF 65000");
    }

    #[test]
    fn broken_dictionaries_are_rejected() {
        assert!(read(b"nope").is_none());
        let data = dictionary();
        for length in 0..data.len() - 1 {
            assert!(read(&data[..length]).is_none(), "length {length}");
        }
    }
}
