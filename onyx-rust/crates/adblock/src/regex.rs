//! محرك regex صغير آمن لقواعد `/…/` (TEAM9): محاكاة
//! Thompson NFA بلا backtracking، فلا ReDoS من قائمة
//! معادية — زمن المطابقة خطي في طول النص × الحالات،
//! بسقوف صريحة على طول النمط وعدد الحالات وتوسع
//! التكرار `{n,m}`.
//!
//! المدعوم: حرفي، `.`، `* + ? {n} {n,} {n,m}` (وغير
//! الجشع `*?` إلخ — دلالة المطابقة الوجودية نفسها هنا)،
//! أصناف `[abc] [a-z] [^…]`، هروب `\d \D \w \W \s \S`
//! وحرفي مهروب، مجموعات `(…)` و`(?:…)`، بدائل `|`،
//! مراسٍ `^ $` (بداية/نهاية النص)، و`\b`/`\B` حد كلمة.
//! غير المدعوم يرجع `Err` فتُعدّ القاعدة unsupported
//! ظاهرة لا نصف منفذة: مراجع خلفية `\1`، lookahead/
//! lookbehind، مجموعات مسماة، أعلام مضمّنة `(?i)`،
//! أصناف POSIX `[[:alpha:]]`، و`\p{…}`.

const MAX_PATTERN_CHARS: usize = 512;
const MAX_STATES: usize = 2048;
const MAX_REPEAT: u32 = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Class {
    Ranges(Vec<(char, char)>, bool), // (مديات، منفي)
    Digit(bool),
    Word(bool),
    Space(bool),
    Any,
}
impl Class {
    fn matches(&self, c: char) -> bool {
        match self {
            Class::Any => c != '\n',
            Class::Digit(neg) => c.is_ascii_digit() != *neg,
            Class::Word(neg) => (c.is_ascii_alphanumeric() || c == '_') != *neg,
            Class::Space(neg) => c.is_whitespace() != *neg,
            Class::Ranges(ranges, neg) => {
                ranges.iter().any(|(lo, hi)| *lo <= c && c <= *hi) != *neg
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Inst {
    Char(Class),
    Split(usize, usize),
    Jmp(usize),
    AssertStart,
    AssertEnd,
    AssertWordBoundary(bool), // true=\b false=\B
    Match,
}

/// regex مجمّع جاهز للمطابقة الوجودية (بحث لا مطابقة كاملة،
/// كما قواعد ABP `/…/`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Regex {
    prog: Vec<Inst>,
    source: String,
}

struct Parser {
    chars: Vec<char>,
    pos: usize,
}
impl Parser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }
    fn next(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += 1;
        Some(c)
    }
    fn expect(&mut self, c: char) -> Result<(), String> {
        if self.next() == Some(c) {
            Ok(())
        } else {
            Err(format!("expected {c}"))
        }
    }
}

// AST صغير ثم تجميع؛ التكرار المحدود يُفكّ بنسخ AST
// بسقف MAX_REPEAT فلا انفجار حالات.
#[derive(Debug, Clone)]
enum Ast {
    Empty,
    Class(Class),
    AssertStart,
    AssertEnd,
    WordBoundary(bool),
    Concat(Vec<Ast>),
    Alt(Vec<Ast>),
    Star(Box<Ast>),
    Plus(Box<Ast>),
    Quest(Box<Ast>),
    Repeat(Box<Ast>, u32, Option<u32>),
}

impl Parser {
    fn parse_alt(&mut self) -> Result<Ast, String> {
        let mut branches = vec![self.parse_concat()?];
        while self.peek() == Some('|') {
            self.next();
            branches.push(self.parse_concat()?);
        }
        if branches.len() == 1 {
            Ok(branches.pop().unwrap())
        } else {
            Ok(Ast::Alt(branches))
        }
    }
    fn parse_concat(&mut self) -> Result<Ast, String> {
        let mut items = Vec::new();
        while let Some(c) = self.peek() {
            if c == '|' || c == ')' {
                break;
            }
            items.push(self.parse_repeat()?);
        }
        match items.len() {
            0 => Ok(Ast::Empty),
            1 => Ok(items.pop().unwrap()),
            _ => Ok(Ast::Concat(items)),
        }
    }
    fn parse_repeat(&mut self) -> Result<Ast, String> {
        let atom = self.parse_atom()?;
        let quantified = match self.peek() {
            Some('*') => {
                self.next();
                Ast::Star(Box::new(atom))
            }
            Some('+') => {
                self.next();
                Ast::Plus(Box::new(atom))
            }
            Some('?') => {
                self.next();
                Ast::Quest(Box::new(atom))
            }
            Some('{') => {
                // {n} {n,} {n,m} — غير ذلك { حرفي كما regex.
                let save = self.pos;
                match self.try_parse_brace() {
                    Some((min, max)) => {
                        if min > MAX_REPEAT || max.is_some_and(|m| m > MAX_REPEAT || m < min) {
                            return Err("repeat bound too large".into());
                        }
                        Ast::Repeat(Box::new(atom), min, max)
                    }
                    None => {
                        self.pos = save;
                        atom
                    }
                }
            }
            _ => return Ok(atom),
        };
        // علامة غير الجشع: دلالة وجودية واحدة عندنا.
        if self.peek() == Some('?') {
            self.next();
        }
        // مكمّم فوق مكمّم (a**) خطأ صيغة لا تنفيذ صامت.
        if matches!(self.peek(), Some('*' | '+')) {
            return Err("double quantifier".into());
        }
        Ok(quantified)
    }
    fn try_parse_brace(&mut self) -> Option<(u32, Option<u32>)> {
        self.expect('{').ok()?;
        let min = self.parse_number()?;
        match self.next()? {
            '}' => Some((min, Some(min))),
            ',' => match self.peek()? {
                '}' => {
                    self.next();
                    Some((min, None))
                }
                _ => {
                    let max = self.parse_number()?;
                    self.expect('}').ok()?;
                    Some((min, Some(max)))
                }
            },
            _ => None,
        }
    }
    fn parse_number(&mut self) -> Option<u32> {
        let start = self.pos;
        let mut n: u32 = 0;
        while let Some(c) = self.peek() {
            let Some(d) = c.to_digit(10) else { break };
            n = n.checked_mul(10)?.checked_add(d)?;
            if n > 10_000 {
                return None;
            }
            self.pos += 1;
        }
        (self.pos > start).then_some(n)
    }
    fn parse_atom(&mut self) -> Result<Ast, String> {
        match self.next().ok_or("unexpected end")? {
            '(' => {
                if self.peek() == Some('?') {
                    // (?:…) فقط؛ (?= (?! (?< (?i unsupported.
                    self.next();
                    if self.next() != Some(':') {
                        return Err("unsupported group".into());
                    }
                }
                let inner = self.parse_alt()?;
                self.expect(')')?;
                Ok(inner)
            }
            '[' => Ok(Ast::Class(self.parse_class()?)),
            '.' => Ok(Ast::Class(Class::Any)),
            '^' => Ok(Ast::AssertStart),
            '$' => Ok(Ast::AssertEnd),
            '\\' => self.parse_escape(),
            '*' | '+' | '?' => Err("quantifier without atom".into()),
            c => Ok(Ast::Class(Class::Ranges(vec![(c, c)], false))),
        }
    }
    fn parse_escape(&mut self) -> Result<Ast, String> {
        match self.next().ok_or("trailing backslash")? {
            'd' => Ok(Ast::Class(Class::Digit(false))),
            'D' => Ok(Ast::Class(Class::Digit(true))),
            'w' => Ok(Ast::Class(Class::Word(false))),
            'W' => Ok(Ast::Class(Class::Word(true))),
            's' => Ok(Ast::Class(Class::Space(false))),
            'S' => Ok(Ast::Class(Class::Space(true))),
            'b' => Ok(Ast::WordBoundary(true)),
            'B' => Ok(Ast::WordBoundary(false)),
            'n' => Ok(literal('\n')),
            'r' => Ok(literal('\r')),
            't' => Ok(literal('\t')),
            'f' => Ok(literal('\u{0C}')),
            'v' => Ok(literal('\u{0B}')),
            '0' => Ok(literal('\0')),
            c if c.is_ascii_digit() => Err("backreference unsupported".into()),
            'p' | 'P' | 'k' | 'x' | 'u' => Err("unsupported escape".into()),
            c if c.is_ascii_alphanumeric() => Err(format!("unsupported escape \\{c}")),
            c => Ok(literal(c)),
        }
    }
    fn parse_class(&mut self) -> Result<Class, String> {
        let negated = if self.peek() == Some('^') {
            self.next();
            true
        } else {
            false
        };
        let mut ranges: Vec<(char, char)> = Vec::new();
        let mut first = true;
        loop {
            let c = self.next().ok_or("unterminated class")?;
            if c == ']' && !first {
                break;
            }
            first = false;
            if c == '[' && self.peek() == Some(':') {
                return Err("posix class unsupported".into());
            }
            let lo = if c == '\\' {
                match self.next().ok_or("trailing backslash")? {
                    'd' => {
                        ranges.push(('0', '9'));
                        continue;
                    }
                    'w' => {
                        ranges.extend([('a', 'z'), ('A', 'Z'), ('0', '9'), ('_', '_')]);
                        continue;
                    }
                    's' => {
                        ranges.extend([(' ', ' '), ('\t', '\r')]);
                        continue;
                    }
                    'D' | 'W' | 'S' | 'b' => return Err("unsupported class escape".into()),
                    'n' => '\n',
                    'r' => '\r',
                    't' => '\t',
                    e if e.is_ascii_alphanumeric() => {
                        return Err(format!("unsupported escape \\{e}"))
                    }
                    e => e,
                }
            } else {
                c
            };
            if self.peek() == Some('-') && self.chars.get(self.pos + 1).is_some_and(|n| *n != ']') {
                self.next(); // -
                let hc = self.next().ok_or("unterminated range")?;
                let hi = if hc == '\\' {
                    match self.next().ok_or("trailing backslash")? {
                        'n' => '\n',
                        'r' => '\r',
                        't' => '\t',
                        e if !e.is_ascii_alphanumeric() => e,
                        _ => return Err("unsupported range escape".into()),
                    }
                } else {
                    hc
                };
                if hi < lo {
                    return Err("reversed range".into());
                }
                ranges.push((lo, hi));
            } else {
                ranges.push((lo, lo));
            }
        }
        if ranges.is_empty() {
            return Err("empty class".into());
        }
        Ok(Class::Ranges(ranges, negated))
    }
}

fn literal(c: char) -> Ast {
    Ast::Class(Class::Ranges(vec![(c, c)], false))
}

struct Compiler {
    prog: Vec<Inst>,
    case_insensitive: bool,
}
impl Compiler {
    fn emit(&mut self, inst: Inst) -> Result<usize, String> {
        if self.prog.len() >= MAX_STATES {
            return Err("regex too large".into());
        }
        self.prog.push(inst);
        Ok(self.prog.len() - 1)
    }
    fn compile(&mut self, ast: &Ast) -> Result<(), String> {
        match ast {
            Ast::Empty => Ok(()),
            Ast::Class(c) => {
                let class = if self.case_insensitive {
                    fold_case(c)
                } else {
                    c.clone()
                };
                self.emit(Inst::Char(class))?;
                Ok(())
            }
            Ast::AssertStart => {
                self.emit(Inst::AssertStart)?;
                Ok(())
            }
            Ast::AssertEnd => {
                self.emit(Inst::AssertEnd)?;
                Ok(())
            }
            Ast::WordBoundary(b) => {
                self.emit(Inst::AssertWordBoundary(*b))?;
                Ok(())
            }
            Ast::Concat(items) => {
                for item in items {
                    self.compile(item)?;
                }
                Ok(())
            }
            Ast::Alt(branches) => {
                // سلسلة Split/Jmp قياسية.
                let mut jmp_fixups = Vec::new();
                for (i, branch) in branches.iter().enumerate() {
                    if i + 1 == branches.len() {
                        self.compile(branch)?;
                    } else {
                        let split = self.emit(Inst::Split(0, 0))?;
                        let branch_start = self.prog.len();
                        self.compile(branch)?;
                        let jmp = self.emit(Inst::Jmp(0))?;
                        jmp_fixups.push(jmp);
                        let next_start = self.prog.len();
                        self.prog[split] = Inst::Split(branch_start, next_start);
                    }
                }
                let end = self.prog.len();
                for jmp in jmp_fixups {
                    self.prog[jmp] = Inst::Jmp(end);
                }
                Ok(())
            }
            Ast::Star(inner) => {
                let split = self.emit(Inst::Split(0, 0))?;
                let body = self.prog.len();
                self.compile(inner)?;
                self.emit(Inst::Jmp(split))?;
                let end = self.prog.len();
                self.prog[split] = Inst::Split(body, end);
                Ok(())
            }
            Ast::Plus(inner) => {
                let body = self.prog.len();
                self.compile(inner)?;
                let split = self.emit(Inst::Split(body, 0))?;
                let end = self.prog.len();
                self.prog[split] = Inst::Split(body, end);
                Ok(())
            }
            Ast::Quest(inner) => {
                let split = self.emit(Inst::Split(0, 0))?;
                let body = self.prog.len();
                self.compile(inner)?;
                let end = self.prog.len();
                self.prog[split] = Inst::Split(body, end);
                Ok(())
            }
            Ast::Repeat(inner, min, max) => {
                for _ in 0..*min {
                    self.compile(inner)?;
                }
                match max {
                    None => {
                        if *min == 0 {
                            self.compile(&Ast::Star(inner.clone()))?;
                        } else {
                            // min نسخ ثم نجمة إضافية = {min,}
                            self.compile(&Ast::Star(inner.clone()))?;
                        }
                    }
                    Some(m) => {
                        for _ in *min..*m {
                            self.compile(&Ast::Quest(inner.clone()))?;
                        }
                    }
                }
                Ok(())
            }
        }
    }
}

impl Regex {
    pub fn new(pattern: &str) -> Result<Self, String> {
        Self::new_with_case(pattern, false)
    }

    /// تجميع غير حساس لحالة الأحرف (افتراض ABP بلا
    /// `$match-case`): الحرفيات ومديات الأصناف تُوسّع
    /// للحالتين عند التجميع، فلا تنكسر `\D`/`\W` كما
    /// لو صغّرنا نص النمط نفسه.
    pub fn new_with_case(pattern: &str, case_insensitive: bool) -> Result<Self, String> {
        if pattern.chars().count() > MAX_PATTERN_CHARS {
            return Err("regex pattern too long".into());
        }
        let mut parser = Parser {
            chars: pattern.chars().collect(),
            pos: 0,
        };
        let ast = parser.parse_alt()?;
        if parser.pos != parser.chars.len() {
            return Err("trailing characters".into());
        }
        let mut compiler = Compiler {
            prog: Vec::new(),
            case_insensitive,
        };
        compiler.compile(&ast)?;
        compiler.emit(Inst::Match)?;
        Ok(Regex {
            prog: compiler.prog,
            source: pattern.to_string(),
        })
    }
    pub fn source(&self) -> &str {
        &self.source
    }
    pub fn state_count(&self) -> usize {
        self.prog.len()
    }

    /// بحث وجودي: أي موضع بداية يطابق. محاكاة NFA
    /// بمجموعات حالات؛ لا backtracking.
    pub fn is_match(&self, text: &str) -> bool {
        let chars: Vec<char> = text.chars().collect();
        // بداية ضمنية .*? : نحقن حالة البداية عند كل موضع.
        let mut current: Vec<bool> = vec![false; self.prog.len()];
        for pos in 0..=chars.len() {
            self.add_state(&mut current, 0, &chars, pos);
            if current
                .iter()
                .enumerate()
                .any(|(i, on)| *on && self.prog[i] == Inst::Match)
            {
                return true;
            }
            if pos == chars.len() {
                break;
            }
            let c = chars[pos];
            let mut next = vec![false; self.prog.len()];
            for (i, on) in current.iter().enumerate() {
                if *on {
                    if let Inst::Char(class) = &self.prog[i] {
                        if class.matches(c) {
                            self.add_state(&mut next, i + 1, &chars, pos + 1);
                        }
                    }
                }
            }
            current = next;
        }
        false
    }

    fn add_state(&self, set: &mut [bool], pc: usize, chars: &[char], pos: usize) {
        // إغلاق epsilon بكومة صريحة؛ set يمنع الحلقات.
        let mut stack = vec![pc];
        while let Some(pc) = stack.pop() {
            if pc >= self.prog.len() || set[pc] {
                continue;
            }
            match &self.prog[pc] {
                Inst::Split(a, b) => {
                    set[pc] = true;
                    stack.push(*a);
                    stack.push(*b);
                }
                Inst::Jmp(t) => {
                    set[pc] = true;
                    stack.push(*t);
                }
                Inst::AssertStart => {
                    set[pc] = true;
                    if pos == 0 {
                        stack.push(pc + 1);
                    }
                }
                Inst::AssertEnd => {
                    set[pc] = true;
                    if pos == chars.len() {
                        stack.push(pc + 1);
                    }
                }
                Inst::AssertWordBoundary(want) => {
                    set[pc] = true;
                    let before = pos > 0 && is_word(chars[pos - 1]);
                    let after = pos < chars.len() && is_word(chars[pos]);
                    if (before != after) == *want {
                        stack.push(pc + 1);
                    }
                }
                Inst::Char(_) | Inst::Match => {
                    set[pc] = true;
                }
            }
        }
    }
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// توسيع مديات ASCII للحالتين (قبل دلالة النفي في
/// الصنف، فـ`[^a]` غير الحساس يستبعد `A` أيضًا).
fn fold_case(class: &Class) -> Class {
    match class {
        Class::Ranges(ranges, neg) => {
            let mut out = ranges.clone();
            for c in ('a'..='z').chain('A'..='Z') {
                if ranges.iter().any(|(lo, hi)| *lo <= c && c <= *hi) {
                    let other = if c.is_ascii_lowercase() {
                        c.to_ascii_uppercase()
                    } else {
                        c.to_ascii_lowercase()
                    };
                    out.push((other, other));
                }
            }
            Class::Ranges(out, *neg)
        }
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(pattern: &str, text: &str) -> bool {
        Regex::new(pattern).unwrap().is_match(text)
    }

    #[test]
    fn regex_basics_classes_anchors_alternation() {
        assert!(m(r"ad[0-9]+\.js", "https://x.example/ad42.js?v=1"));
        assert!(!m(r"ad[0-9]+\.js", "https://x.example/ad.js"));
        assert!(m(r"^https://(ads|tracker)\.", "https://tracker.example/x"));
        assert!(!m(
            r"^https://(ads|tracker)\.",
            "https://news.example/?u=ads."
        ));
        assert!(m(r"\.(gif|png)$", "https://x.example/a.png"));
        assert!(!m(r"\.(gif|png)$", "https://x.example/a.png?v=1"));
        assert!(m(r"[^a-z]track", "https://x.example/1track"));
        assert!(m(r"\btrack(er)?\b", "a tracker b"));
        assert!(m(r"a{2,3}b", "xaabx"));
        assert!(!m(r"a{2,3}b", "xabx"));
        assert!(m(r"colou?r", "color"));
        assert!(m(r"(?:ab)+c", "xababc"));
        assert!(m(r"\d{4}", "id=1234"));
    }

    #[test]
    fn regex_unsupported_is_error_not_half() {
        for bad in [
            r"(a)\1",
            r"a(?=b)",
            r"(?i)ads",
            r"[[:alpha:]]+",
            r"\p{L}+",
            "a**",
            "(unclosed",
            "[z-a]",
        ] {
            assert!(Regex::new(bad).is_err(), "{bad}");
        }
        assert!(Regex::new(&"a".repeat(600)).is_err());
        assert!(Regex::new("a{101}").is_err());
    }

    #[test]
    fn regex_case_insensitive_keeps_escapes() {
        let re = Regex::new_with_case(r"Ads/[A-Z]+\.JS", true).unwrap();
        assert!(re.is_match("https://x.example/ads/banner.js"));
        let re = Regex::new_with_case(r"[^a]track", true).unwrap();
        assert!(!re.is_match("Atrack"));
        assert!(re.is_match("1track"));
        // \D لا تنقلب \d بتصغير النمط.
        let re = Regex::new_with_case(r"\D+", true).unwrap();
        assert!(re.is_match("abc"));
        assert!(!re.is_match("123"));
    }

    #[test]
    fn regex_no_catastrophic_backtracking() {
        // نمط ReDoS كلاسيكي: NFA ينهيه خطيًا.
        let re = Regex::new(r"(a+)+$").unwrap();
        let text = format!("{}b", "a".repeat(200));
        assert!(!re.is_match(&text));
        assert!(re.is_match(&"a".repeat(200)));
    }
}
