//! Private keys in texts of every kind, and which of their lines are hidden. The tests of `wave-viewer` read this file too: what
//! is hidden here must not be shown there.

/// Texts line by line, one letter for each as [`line`] has it, and behind that `#` for each line that is hidden as a whole.
pub const TEXTS: [(&str, &str, &str); 46] = [
    ("RSA", "tBkksEt", ".#####."),
    ("PGP", "tPv_kks=Qt", ".########."),
    ("OpenSSH", "tOkkot", ".####."),
    ("with a password", "tBh_kksEt", ".#######."),
    ("a certificate", "tCkksct", ".#####."),
    ("only its first and last line", "tBEt", ".##."),
    ("prose inside", "tBktkEt", ".#####."),
    ("two keys", "tBksEBksEt", ".########."),
    ("two keys, prose between", "tBksEtBksEt", ".####.####."),
    ("without its end", "tBkkst", ".####."),
    ("without its end, at the end", "tBkk", ".###"),
    (
        "without its end, another one below",
        "tBkkBkkEt",
        ".#######.",
    ),
    ("only named", "tBt", ".#."),
    ("named, and a word", "tBwt", ".##."),
    ("the end of another one", "tBkkQt", ".####."),
    ("its last lines", "kksEt", "####."),
    ("its last lines, PGP", "kks=Qt", "#####."),
    ("its last lines, headers", "h_kkEt", "#####."),
    ("an end alone", "tEt", ".#."),
    ("an end below a word", "twEt", ".##."),
    ("ends", "tEEkEt", ".####."),
    ("two in a line", "tB2Et", ".###."),
    ("written line ends", "tBnEt", ".###."),
    ("dashes in common", "tGt", ".#."),
    ("dashes in common, the key goes on", "tGkkst", ".####."),
    ("end and beginning", "tBkgkEt", ".#####."),
    ("apart", "tBkxkEt", ".#####."),
    ("in one line", "tWt", "..."),
    ("in one line, a key below", "tWBkEt", "..###."),
    ("in one line, cut", "tUkkst", ".####."),
    ("in one line, its last lines", "tTt", ".#."),
    ("in one line, its last lines, more above", "kkTt", "###."),
    ("no key at all", "tkkkst", "......"),
    ("words", "twwt", "...."),
    // Each mark belongs to a key of its own, above and below. So short that the scan makes nothing of it.
    ("end and beginning, short lines", "tsgst", ".###."),
    ("apart, short lines", "tsxst", ".###."),
    // Here the scan finds a key where only some of its lines looked like one before.
    ("PGP without its end", "tPv_kks=t", ".#######."),
    ("its last lines, PGP's header", "v_kkkQt", "######."),
    ("two in a line, cut", "tB2st", ".###."),
    ("two in a line, its last lines", "2kEt", "###."),
    ("two in a line, three full ones", "2kkEt", "####."),
    ("written line ends, cut", "tBnst", ".###."),
    ("written line ends, its last lines", "nkEt", "###."),
    ("end and beginning, cut", "tBkgkst", ".#####."),
    ("end and beginning, its last lines", "kkkgkkEt", "#######."),
    ("apart, its last lines", "kkkxkkEt", "#######."),
];

/// How a line may be written: what stands before it, and what behind it.
const WRITTEN: [(&str, &str); 9] = [
    ("", ""),
    ("", "\r"),
    ("  \"", "\\n\" +"),
    ("// ", ""),
    (" * ", ""),
    ("> ", ""),
    ("[", "],"),
    // To the scan these can be words of the line. Of several words in one line neither reading makes a key then.
    ("- ", ""),
    ("+", ""),
];

pub fn written(letters: &str) -> &'static [(&'static str, &'static str)] {
    let most = if letters.contains('2') {
        7
    } else {
        WRITTEN.len()
    };
    &WRITTEN[..most]
}

/// The first or the last line of a block. Put together at run time, or the scan finds it in this repository.
fn mark(word: &str, label: &str) -> String {
    let label = label.replace('*', &format!("PRIVATE {}", "KEY"));
    format!("{0}{word} {label}{0}", "-".repeat(5))
}

pub fn line(letter: char) -> String {
    let (begin, end) = (mark("BEGIN", "RSA *"), mark("END", "RSA *"));
    let key = format!("MIIEpAIBAAKCAQEA0001{}", "xYz9".repeat(11));
    match letter {
        'B' => begin,
        'E' => end,
        'P' => mark("BEGIN", "PGP * BLOCK"),
        'Q' => mark("END", "PGP * BLOCK"),
        'O' => mark("BEGIN", "OPENSSH *"),
        'o' => mark("END", "OPENSSH *"),
        'C' => mark("BEGIN", "CERTIFICATE"),
        'c' => mark("END", "CERTIFICATE"),
        // The body: a full line, two with other line ends, the last one, and PGP's checksum.
        'k' => key,
        '2' => format!("{key} {key}"),
        'n' => format!("{key}\\n{key}"),
        's' => "c2hvcnQ=".into(),
        '=' => "=aB1x".into(),
        // What may stand above it.
        'h' => "Proc-Type: 4,ENCRYPTED".into(),
        'v' => "Version: 2".into(),
        '_' => String::new(),
        // Two marks in one line, with their dashes in common or not.
        'G' => format!("{begin}{}", &end[5..]),
        'g' => format!("{end}{}", &begin[5..]),
        'x' => format!("{end} {begin}"),
        // A key in one line: whole, without its end, and without its beginning.
        'W' => format!("it = \"{begin}\\n{key}\\n{end}\""),
        'U' => format!("it = \"{begin}\\n{key}\\n"),
        'T' => format!("it = \"{key}\\n{key}\\n{key}\\n{end}\""),
        'w' => "after".into(),
        't' => "a line of prose".into(),
        _ => unreachable!("{letter}"),
    }
}

pub fn lines(letters: &str, (before, behind): (&str, &str)) -> Vec<String> {
    let all = letters.chars().map(line);
    all.map(|line| format!("{before}{line}{behind}")).collect()
}
