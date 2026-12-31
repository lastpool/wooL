//! Names of the player's taken out of what a report holds, so that it can be
//! handed on: the folder under `Users` in any path, however it is written,
//! and the user's and the PC's name wherever they stand as a word.

/// Folders under `Users` that are nobody's.
const NOBODYS: [&str; 4] = ["public", "default", "all users", "default user"];
/// User names that tell nothing, and that logs are full of.
const COMMON: [&str; 15] = [
    "user", "admin", "administrator", "player", "gamer", "game", "wool", "home", "owner", "title", "desktop", "default",
    "guest", "test", "windows",
];

/// What is taken out.
pub struct Names {
    /// A word, in lower case, and what is written for it.
    words: Vec<(Vec<char>, &'static str)>,
}

impl Names {
    /// This PC's.
    pub fn of_this_pc() -> Names {
        let var = |name: &str| std::env::var(name).unwrap_or_default();
        let profile = var("USERPROFILE");
        let folder = profile.rsplit(['\\', '/']).find(|p| !p.is_empty()).unwrap_or("").to_owned();
        Names::new(&[var("USERNAME"), folder], &var("COMPUTERNAME"))
    }

    pub(super) fn new(users: &[String], pc: &str) -> Names {
        let mut words: Vec<(Vec<char>, &'static str)> = Vec::new();
        for (name, shown) in users.iter().map(|u| (u.as_str(), "<user>")).chain([(pc, "<pc>")]) {
            let lower: Vec<char> = name.trim().chars().flat_map(char::to_lowercase).collect();
            // (Two letters are too often something else.)
            if lower.len() > 2 && !COMMON.contains(&&*lower.iter().collect::<String>()) && words.iter().all(|w| w.0 != lower) {
                words.push((lower, shown));
            }
        }
        // The longer first: one may be the beginning of another.
        words.sort_by_key(|w| std::cmp::Reverse(w.0.len()));
        Names { words }
    }

    pub fn mask(&self, text: &str) -> String {
        self.numbers_out(&users_folders_out(&self.words_out(text)))
    }

    /// A register can hold a name as a number (up to eight letters, the first
    /// one last): each number written `0x...` without it.
    fn numbers_out(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(at) = rest.find("0x") {
            let digits = &rest[at + 2..];
            let digits = &digits[..digits.find(|c: char| !c.is_ascii_hexdigit()).unwrap_or(digits.len())];
            out.push_str(&rest[..at + 2]);
            rest = &rest[at + 2 + digits.len()..];
            // (Three letters are the shortest name.)
            let number = if digits.len() >= 6 { u64::from_str_radix(digits, 16).ok() } else { None };
            let mut bytes = number.unwrap_or(0).to_le_bytes();
            self.blank(&mut bytes);
            match number {
                Some(n) if u64::from_le_bytes(bytes) != n => {
                    out.push_str(&format!("{:0width$x}", u64::from_le_bytes(bytes), width = digits.len()));
                }
                _ => out.push_str(digits),
            }
        }
        out.push_str(rest);
        out
    }

    /// Zeroes the names in a piece of memory, as text of one byte a letter
    /// (UTF-8) and of two (UTF-16), wherever they stand.
    pub fn blank(&self, bytes: &mut [u8]) {
        for (word, _) in &self.words {
            let lower: String = word.iter().collect();
            let forms = [lower.to_uppercase(), lower];
            let narrow = forms.each_ref().map(|f| f.as_bytes().to_vec());
            let wide = forms.each_ref().map(|f| f.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>());
            // (Letters of ASCII in any mix of cases; others all small or all large.)
            for form in narrow.iter().chain(&wide) {
                let mut at = 0;
                while at + form.len() <= bytes.len() {
                    if bytes[at..at + form.len()].eq_ignore_ascii_case(form) {
                        bytes[at..at + form.len()].fill(0);
                    }
                    at += 1;
                }
            }
        }
    }

    fn words_out(&self, text: &str) -> String {
        if self.words.is_empty() {
            return text.to_owned();
        }
        let mut out = String::with_capacity(text.len());
        let (mut rest, mut before) = (text, ' ');
        'text: while let Some(c) = rest.chars().next() {
            if !before.is_alphanumeric() && c.is_alphanumeric() {
                for (word, shown) in &self.words {
                    if let Some(after) = strip(rest, word)
                        && !after.chars().next().is_some_and(char::is_alphanumeric)
                    {
                        out.push_str(shown);
                        (rest, before) = (after, '>');
                        continue 'text;
                    }
                }
            }
            out.push(c);
            (rest, before) = (&rest[c.len_utf8()..], c);
        }
        out
    }
}

/// `text` after `word` (in lower case), if it begins with it in any case.
fn strip<'a>(text: &'a str, word: &[char]) -> Option<&'a str> {
    let mut word = word.iter();
    for (at, c) in text.char_indices() {
        if word.as_slice().is_empty() {
            return Some(&text[at..]);
        }
        for lower in c.to_lowercase() {
            if word.next() != Some(&lower) {
                return None;
            }
        }
    }
    word.as_slice().is_empty().then_some("")
}

/// The folder after each `Users` that stands between separators: `\`, `/`, and
/// `\\` as a quoted path has them.
fn users_folders_out(text: &str) -> String {
    let separator = |c: char| c == '\\' || c == '/';
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.char_indices().find(|&(i, c)| separator(c) && begins_users(&rest[i + 1..])).map(|(i, _)| i) {
        let name = at + 1 + "users".len();
        let name = name + rest[name..].find(|c| !separator(c)).unwrap_or(rest.len() - name);
        out.push_str(&rest[..name]);
        rest = &rest[name..];
        // To the next separator; where the path ends with the name, a name of
        // one word.
        let end = rest.find(|c: char| separator(c) || c.is_control() || "\"'<>|:*?,;".contains(c)).unwrap_or(rest.len());
        let end = match rest[end..].chars().next() {
            Some(c) if separator(c) => end,
            _ => rest[..end].find(' ').unwrap_or(end),
        };
        let folder = &rest[..end];
        out.push_str(if folder.is_empty() || NOBODYS.contains(&&*folder.to_lowercase()) { folder } else { "<user>" });
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

fn begins_users(text: &str) -> bool {
    let (Some(word), Some(after)) = (text.get(..5), text.get(5..)) else { return false };
    word.eq_ignore_ascii_case("users") && after.starts_with(['\\', '/'])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> Names {
        Names::new(&["Someone".into(), "some.one".into()], "THEIR-PC")
    }

    #[test]
    fn the_folder_of_a_user_is_out_of_every_kind_of_path() {
        let n = Names::new(&[], "");
        for (text, masked) in [
            (r"at C:\Users\Someone\wool\bin", r"at C:\Users\<user>\wool\bin"),
            (r"c:/users/Someone/x and D:\USERS\an other\y", r"c:/users/<user>/x and D:\USERS\<user>\y"),
            // As a quoted path is printed.
            (r#"dir="C:\\Users\\Someone\\wool" found"#, r#"dir="C:\\Users\\<user>\\wool" found"#),
            // The path ends there.
            (r#""C:\Users\Someone" next"#, r#""C:\Users\<user>" next"#),
            (r"home C:\Users\Someone found", r"home C:\Users\<user> found"),
            (r"C:\Users\فلان\لعبة", r"C:\Users\<user>\لعبة"),
            (r"\\?\C:\Users\SOMEO~1\t", r"\\?\C:\Users\<user>\t"),
            // Nobody's, and no such folder.
            (r"C:\Users\Public\x", r"C:\Users\Public\x"),
            (r"D:\superusers\x, \users", r"D:\superusers\x, \users"),
            (r"C:\Users\", r"C:\Users\"),
        ] {
            assert_eq!(n.mask(text), masked, "{text}");
        }
    }

    #[test]
    fn the_names_are_out_wherever_they_are_a_word() {
        assert_eq!(names().mask("SOMEONE's saves of someone, on their-pc: some.one"), "<user>'s saves of <user>, on <pc>: <user>");
        // Part of another word is left, and so are names that tell nothing.
        assert_eq!(names().mask("someones awesomeone"), "someones awesomeone");
        let common = Names::new(&["Player".into(), "xy".into()], "");
        assert_eq!(common.mask("the player xy"), "the player xy");
        assert_eq!(Names::new(&["فهيم".into()], "").mask("حفظ فهيم، وفهيمة"), "حفظ <user>، وفهيمة");
    }

    #[test]
    fn a_name_in_memory_is_zeros_in_both_widths_and_any_case() {
        let n = Names::new(&["Someone".into(), "فهيم".into()], "THEIR-PC");
        let wide = |s: &str| s.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>();
        for name in ["Someone", "SOMEONE", "sOmEoNe", "their-pc", "فهيم"] {
            for piece in [name.as_bytes().to_vec(), wide(name)] {
                // At any place, whole words of memory or not.
                for before in 0..9 {
                    let mut bytes = [vec![7; before], piece.clone(), vec![9; 3]].concat();
                    n.blank(&mut bytes);
                    assert_eq!(bytes, [vec![7; before], vec![0; piece.len()], vec![9; 3]].concat(), "{name}");
                }
            }
        }
        let mut other: Vec<u8> = (0..=255).collect();
        n.blank(&mut other);
        assert_eq!(other, (0..=255).collect::<Vec<u8>>());
        n.blank(&mut []);
    }

    #[test]
    fn a_name_in_a_register_is_no_number_either() {
        let n = Names::new(&["Someone".into()], "ABC");
        let held = |bytes: [u8; 8]| u64::from_le_bytes(bytes);
        let line = |a: u64, b: u64| format!("  rax {a:#x} rbx {b:#x} rcx 0x7ff61234 at wool.exe+0x65020\n");
        assert_eq!(n.mask(&line(held(*b"Someone\0"), held(*b"\x01SOMEONE"))), line(0, 1).replace("0x0 ", "0x00000000000000 ").replace("0x1 ", "0x0000000000000001 "));
        // As UTF-16, of three letters.
        let wide = held([b'a', 0, b'B', 0, b'c', 0, 9, 0]);
        assert_eq!(n.mask(&format!("rdx {wide:#x}")), "rdx 0x9000000000000");
        for text in ["0x", "0xg", "x0x1", "0x12345678901234567890", "rax 0x40 rbx 0xffffffffffffffff"] {
            assert_eq!(n.mask(text), text);
        }
    }

    #[test]
    fn plain_text_stays_as_it_is() {
        for text in ["", "no names here\r\nline", "é \\ / ü", "\\", "users\\"] {
            assert_eq!(names().mask(text), text);
        }
    }
}
