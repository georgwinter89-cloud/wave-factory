//! Changing one value of wave-factory.toml. The file is its owner's: comments, order and every other key stay as they are.

use super::config::{Entry, Key, Setting, read};
use toml_edit::{
    Array, ArrayOfTables, DocumentMut, InlineTable, Item, Table, TableLike, Value, value,
};
use wave_factory::config::Config;

/// The text with the new value. It has passed `wave-factory`'s own reader, and nothing else in it has another value.
pub fn edit(text: &str, key: &Key, new: &Setting) -> Result<String, String> {
    let shape = Shape::of(text);
    let mut doc: DocumentMut = shape
        .plain
        .parse()
        .map_err(|e: toml_edit::TomlError| e.message().to_string())?;
    let odd = "wave-factory.toml is written in a way that this page cannot keep: change it by hand";
    if doc.to_string() != shape.plain {
        return Err(odd.into());
    }
    let old = read(text).and_then(|c| Setting::of(&c, key));
    let new = &with_commands(old, new.clone());
    apply(&mut doc, key, new).ok_or(odd)?;
    let edited = shape.back(&doc.to_string());
    Config::parse(&edited)?;
    let is_right = read(&edited).and_then(|c| Setting::of(&c, key)).as_ref() == Some(new);
    let (before, after) = (without(text, key), without(&edited, key));
    if !is_right || before.is_none() || before != after {
        return Err(odd.into());
    }
    Ok(edited)
}

/// Everything in the file but this key. A table that then holds nothing says as much as none.
fn without(text: &str, key: &Key) -> Option<toml::Table> {
    let mut all: toml::Table = text.parse().ok()?;
    match key.table {
        None => {
            all.remove(key.entry);
        }
        Some(name) => {
            if let Some(toml::Value::Table(table)) = all.get_mut(name) {
                table.remove(key.entry);
                if table.is_empty() {
                    all.remove(name);
                }
            }
        }
    }
    Some(all)
}

/// What `toml_edit` does not keep about a text: the mark at its beginning, its line ends, and a last line without one.
struct Shape {
    mark: bool,
    crlf: bool,
    ended: bool,
    plain: String,
}

impl Shape {
    fn of(text: &str) -> Shape {
        let bare = text.strip_prefix('\u{feff}');
        let mark = bare.is_some();
        let bare = bare.unwrap_or(text);
        // A text with both kinds is not changed here and fails the comparison after it.
        let crlf =
            bare.contains("\r\n") && bare.matches('\n').count() == bare.matches("\r\n").count();
        let mut plain = if crlf {
            bare.replace("\r\n", "\n")
        } else {
            bare.to_string()
        };
        let ended = plain.is_empty() || plain.ends_with('\n');
        if !ended {
            plain.push('\n');
        }
        Shape {
            mark,
            crlf,
            ended,
            plain,
        }
    }

    fn back(&self, text: &str) -> String {
        let mut text = text.to_string();
        if !self.ended && text.ends_with('\n') {
            text.pop();
        }
        if self.crlf {
            text = text.replace('\n', "\r\n");
        }
        if self.mark {
            text.insert(0, '\u{feff}');
        }
        text
    }
}

fn apply(doc: &mut DocumentMut, key: &Key, new: &Setting) -> Option<()> {
    match new {
        Setting::Word(s) => put(holder(doc, key, false)?, key.entry, s.as_str().into()),
        Setting::Number(n) => {
            let n = i64::try_from(*n).ok()?;
            put(holder(doc, key, false)?, key.entry, n.into());
        }
        Setting::List(second, all) => entries(doc, key, second, all)?,
    }
    Some(())
}

/// The table that holds the key, made at the end where there is none.
fn holder<'a>(
    doc: &'a mut DocumentMut,
    key: &Key,
    implicit: bool,
) -> Option<&'a mut dyn TableLike> {
    let Some(name) = key.table else {
        return Some(doc.as_table_mut());
    };
    if !doc.contains_key(name) {
        let mut new = Table::new();
        new.set_implicit(implicit);
        doc.insert(name, Item::Table(new));
    }
    doc.get_mut(name)?.as_table_like_mut()
}

/// Sets a value and keeps what stands around it on its line.
fn put(table: &mut dyn TableLike, key: &str, mut new: Value) {
    match table.get_mut(key) {
        Some(Item::Value(old)) => {
            *new.decor_mut() = old.decor().clone();
            *old = new;
        }
        _ => {
            table.insert(key, value(new));
        }
    }
}

/// The new value with what the page does not show of the old one.
fn with_commands(old: Option<Setting>, mut new: Setting) -> Setting {
    let Setting::List(_, all) = &mut new else {
        return new;
    };
    let old = match old {
        Some(Setting::List(_, old)) => old,
        _ => Vec::new(),
    };
    for e in all.iter_mut() {
        // Only the name says that it is the same program: another one in its place must not get this command.
        let command = e.command.take().or_else(|| {
            let before = old.iter().find(|o| o.name == e.name)?;
            before.command.clone()
        });
        e.command = command.filter(|c| !c.is_empty());
    }
    new
}

/// Sets an entry's fields. One without a note gets none.
fn fill(table: &mut dyn TableLike, second: &str, e: &Entry) {
    for (key, text) in [("name", &e.name), (second, &e.text)] {
        let old = table.get(key).and_then(Item::as_str);
        if old != Some(text) && !(old.is_none() && text.is_empty()) {
            put(table, key, text.as_str().into());
        }
    }
    match &e.command {
        Some(command) if table.get("command").and_then(Item::as_str) != Some(command) => {
            put(table, "command", command.as_str().into());
        }
        Some(_) => {}
        None => {
            table.remove("command");
        }
    }
}

/// What happens to the entries of a list, in this order: some are changed where they stand, some go, some are added.
struct Steps {
    /// For each old entry the new one it becomes.
    stay: Vec<Option<usize>>,
    /// The new entries that no old one becomes.
    add: Vec<usize>,
}

/// For each old entry the new one that it is. It is known by its name; one that got another name, by what else it says or by
/// its place.
fn pairs(old: &[Entry], new: &[Entry]) -> Vec<Option<usize>> {
    let mut stay: Vec<Option<usize>> = old
        .iter()
        .map(|o| new.iter().position(|n| n.name == o.name))
        .collect();
    for (i, o) in old
        .iter()
        .enumerate()
        .filter(|(i, _)| stay[*i].is_none())
        .collect::<Vec<_>>()
    {
        let same_text = (0..new.len()).find(|n| free(&stay, *n) && new[*n].text == o.text);
        let same_place = (old.len() == new.len() && free(&stay, i)).then_some(i);
        stay[i] = same_text.or(same_place);
    }
    stay
}

fn free(stay: &[Option<usize>], n: usize) -> bool {
    !stay.contains(&Some(n))
}

fn compare(old: &[Entry], new: &[Entry]) -> Steps {
    let mut stay = pairs(old, new);
    let kept: Vec<usize> = stay.iter().flatten().copied().collect();
    if !kept.is_sorted() {
        // Another order: the places stay, and what they say moves.
        stay = (0..old.len())
            .map(|i| (i < new.len()).then_some(i))
            .collect();
    }
    let add = (0..new.len()).filter(|n| free(&stay, *n)).collect();
    Steps { stay, add }
}

fn entries(doc: &mut DocumentMut, key: &Key, second: &str, new: &[Entry]) -> Option<()> {
    let is_inline = (key.table).is_some_and(|p| doc.get(p).is_some_and(Item::is_inline_table));
    let holder = holder(doc, key, true)?;
    if !holder.contains_key(key.entry) {
        let empty = if is_inline {
            value(Array::new())
        } else {
            Item::ArrayOfTables(ArrayOfTables::new())
        };
        holder.insert(key.entry, empty);
    }
    let left = match holder.get_mut(key.entry)? {
        Item::ArrayOfTables(all) => in_tables(all, second, new)?,
        Item::Value(Value::Array(all)) => {
            in_array(all, second, new)?;
            Vec::new()
        }
        _ => return None,
    };
    for (position, comment) in left {
        leave(doc, position, &comment);
    }
    Some(())
}

fn entry_of(t: &dyn TableLike, second: &str) -> Option<Entry> {
    let text = |k: &str| {
        t.get(k)
            .map_or(Some(String::new()), |v| Some(v.as_str()?.to_string()))
    };
    Some(Entry {
        name: text("name")?,
        text: text(second)?,
        command: match t.get("command") {
            Some(command) => Some(command.as_str()?.into()),
            None => None,
        },
    })
}

/// Gives back the comments that stood above a removed entry and are about more than it, with its place in the file.
fn in_tables(all: &mut ArrayOfTables, second: &str, new: &[Entry]) -> Option<Vec<(isize, String)>> {
    let old: Vec<Entry> = all
        .iter()
        .map(|t| entry_of(t, second))
        .collect::<Option<_>>()?;
    let steps = compare(&old, new);
    let mut left = Vec::new();
    for (i, to) in steps.stay.iter().enumerate().rev() {
        match to {
            Some(n) => fill(all.get_mut(i)?, second, &new[*n]),
            None => {
                let gone = all.remove(i);
                let above = gone.decor().prefix().and_then(|p| p.as_str()).unwrap_or("");
                let comment = about_more(above, i == 0);
                if !comment.is_empty() {
                    left.push((gone.position().unwrap_or(0), comment.to_string()));
                }
            }
        }
    }
    for n in steps.add {
        let mut t = Table::new();
        fill(&mut t, second, &new[n]);
        all.insert(n.min(all.len()), t);
    }
    Some(left)
}

/// Of the comments above an entry those that are not about it alone: above the first one all of them, for they
/// introduce the list, and above another one those that an empty line parts from it.
fn about_more(above: &str, is_first: bool) -> &str {
    let kept = if is_first {
        above
    } else {
        above.rfind("\n\n").map_or("", |at| &above[..=at])
    };
    if kept.contains('#') { kept } else { "" }
}

/// Puts a comment above the next table after a place in the file, else at the file's end.
fn leave(doc: &mut DocumentMut, position: isize, comment: &str) {
    let mut next = None;
    each_table(doc.as_table_mut(), &mut |t| {
        // A table that is only the name before a dot has no line of its own.
        let place = t.position().filter(|_| !t.is_implicit() && !t.is_dotted());
        if let Some(p) = place.filter(|p| *p > position && next.is_none_or(|n| *p < n)) {
            next = Some(p);
        }
    });
    let above = |old: &str| format!("{}\n{old}", comment.trim_end_matches('\n'));
    let Some(next) = next else {
        let old = doc.trailing().as_str().unwrap_or("").to_string();
        doc.set_trailing(above(&old));
        return;
    };
    each_table(doc.as_table_mut(), &mut |t| {
        if t.position() == Some(next) {
            let old = t
                .decor()
                .prefix()
                .and_then(|p| p.as_str())
                .unwrap_or("")
                .to_string();
            t.decor_mut().set_prefix(above(&old));
        }
    });
}

fn each_table(t: &mut Table, each: &mut dyn FnMut(&mut Table)) {
    for (_, item) in t.iter_mut() {
        match item {
            Item::Table(t) => {
                each(t);
                each_table(t, each);
            }
            Item::ArrayOfTables(all) => {
                for t in all.iter_mut() {
                    each(t);
                    each_table(t, each);
                }
            }
            _ => {}
        }
    }
}

fn in_array(all: &mut Array, second: &str, new: &[Entry]) -> Option<()> {
    let entry = |v: &Value| entry_of(v.as_inline_table()?, second);
    let old: Vec<Entry> = all.iter().map(entry).collect::<Option<_>>()?;
    let steps = compare(&old, new);
    for (i, to) in steps.stay.iter().enumerate().rev() {
        match to {
            Some(n) => fill(all.get_mut(i)?.as_inline_table_mut()?, second, &new[*n]),
            None => {
                all.remove(i);
            }
        }
    }
    for n in steps.add {
        let mut t = InlineTable::new();
        fill(&mut t, second, &new[n]);
        let mut v = Value::InlineTable(t);
        // It stands on its line the way the others do.
        let at = n.min(all.len());
        match all.get(at.max(1) - 1) {
            Some(before) => {
                let indent = before
                    .decor()
                    .prefix()
                    .and_then(|p| p.as_str())
                    .unwrap_or(" ");
                let indent = indent
                    .rfind('\n')
                    .map_or(" ", |at| &indent[at..])
                    .to_string();
                v.decor_mut().set_prefix(indent);
                all.insert_formatted(at, v);
            }
            None => all.push(v),
        }
    }
    Some(())
}
