
#[cfg(not(feature = "std"))]
use crate::compat::F64Ext;
use alloc::string::String;
use alloc::vec::Vec;

use crate::model::{LangInfo, Token, Units};

#[derive(Clone, Debug, Default)]
pub struct W {
    pub w: String,
    pub t: f64,
    pub te: f64,
    pub tw: f64,
    pub lp: f32,
    pub ts: Vec<(usize, f64)>,
    pub join: bool,
}

pub const EOU_TOKEN: u32 = 12;

pub fn words(pieces: &[String], tk: &[Token], t0: f64) -> Vec<W> {
    let mut out: Vec<W> = Vec::new();
    for k in tk.iter().filter(|k| k.id != EOU_TOKEN) {
        let p = pieces.get(k.id as usize).map_or("", |s| s.as_str());
        let t = t0 + k.frame as f64 * 0.04;
        match out.last_mut() {
            Some(last) if !p.starts_with('▁') => {
                last.ts.push((last.w.len(), t));
                last.w.push_str(p);
                last.te = t;
                if p.chars().any(char::is_alphanumeric) {
                    last.tw = t;
                }
                last.lp = k.logp;
            }
            _ => out.push(W { w: p.replace('▁', ""), t, te: t, tw: t, lp: k.logp, ts: alloc::vec![(0, t)], join: false }),
        }
    }
    out.retain(|w| !w.w.is_empty());
    out
}

pub fn units(ws: Vec<W>, mode: Units) -> Vec<W> {
    match mode {
        Units::Word => ws,
        Units::Char => {
            let mut out = Vec::with_capacity(ws.len());
            for w in ws {
                if w.w.chars().any(wide) { char_units(w, &mut out) } else { out.push(w) }
            }
            out
        }
        Units::Khmer => khmer_units(ws),
    }
}

fn khmer_units(ws: Vec<W>) -> Vec<W> {
    let khmer = |c: char| ('\u{1780}'..='\u{17FF}').contains(&c);
    let latin = |c: char| c.is_ascii_alphanumeric() || c.is_alphabetic() && !khmer(c);
    let mut out = Vec::with_capacity(ws.len());
    for w in ws {
        if !w.w.chars().any(khmer) {
            out.push(w);
            continue;
        }
        let ch: Vec<(usize, char)> = w.w.char_indices().collect();
        let mut cl: Vec<(usize, usize)> = Vec::new();
        let mut a = 0;
        for i in 1..=ch.len() {
            let new = i == ch.len() || {
                let (c, p) = (ch[i].1, ch[i - 1].1);
                p != '\u{17D2}'
                    && match c {
                        '\u{1780}'..='\u{17B3}' => true,
                        c if latin(c) => !(latin(p) || matches!(p, '.' | ',' | ':' | '\'' | '-')),
                        '«' | '(' | '"' | '“' => true,
                        _ => false,
                    }
            };
            if new {
                cl.push((a, i));
                a = i;
            }
        }
        let bare = |(x, y): (usize, usize)| {
            ('\u{1780}'..='\u{17A2}').contains(&ch[x].1)
                && ch[x + 1..y].iter().all(|&(_, c)| matches!(c, '\u{17C9}'..='\u{17D1}' | '\u{17D3}' | '\u{17DD}'))
        };
        let has = |(x, y): (usize, usize), c: char| ch[x..y].iter().any(|&(_, d)| d == c);
        let mut fin: Vec<bool> = cl.iter().map(|&r| has(r, '\u{17CB}')).collect();
        let mut keep = vec![true; cl.len()];
        for i in (1..cl.len()).rev() {
            let before_sub = cl.get(i + 1).is_some_and(|&r| keep[i + 1] && has(r, '\u{17D2}'));
            let own = before_sub && bare(cl[i - 1]) && !has(cl[i], '\u{17CB}');
            if keep[i] && bare(cl[i]) && !own && !fin[i - 1] && khmer(ch[cl[i - 1].1 - 1].1) && !matches!(ch[cl[i - 1].1 - 1].1, '\u{17D4}'..='\u{17DC}') {
                cl[i - 1].1 = cl[i].1;
                fin[i - 1] = true;
                keep[i] = false;
            }
        }
        let time = |bt: usize| w.ts.iter().rev().find(|(o, _)| *o <= bt).map_or(w.t, |x| x.1);
        for (k, &(x, y)) in cl.iter().enumerate().filter(|(i, _)| keep[*i]) {
            let (b0, b1) = (ch[x].0, ch[y - 1].0);
            let end = if y < ch.len() { ch[y].0 } else { w.w.len() };
            let (t, te) = (time(b0), time(b1));
            out.push(W { w: w.w[b0..end].into(), t, te, tw: te, lp: w.lp, ts: alloc::vec![(0, t)], join: k > 0 || w.join });
        }
    }
    out
}

fn wide(c: char) -> bool {
    c >= '\u{2E80}' && c.is_alphabetic()
}

fn char_units(w: W, out: &mut Vec<W>) {
    let ch: Vec<(usize, char)> = w.w.char_indices().collect();
    let run = |c: char| c.is_alphanumeric() && !wide(c);
    let opening = |c: char| matches!(c, '«' | '“' | '「' | '『' | '《' | '(' | '（' | '"');
    let mut cl: Vec<(usize, usize)> = Vec::new();
    let mut a = 0;
    for i in 1..=ch.len() {
        let new = i == ch.len() || {
            let (c, p) = (ch[i].1, ch[i - 1].1);
            !opening(p)
                && (wide(c) || opening(c) || run(c) && !(run(p) || matches!(p, '.' | ',' | ':' | '\'' | '-' | '%')))
        };
        if new {
            cl.push((a, i));
            a = i;
        }
    }
    let time = |bt: usize| w.ts.iter().rev().find(|(o, _)| *o <= bt).map_or(w.t, |x| x.1);
    for (k, &(x, y)) in cl.iter().enumerate() {
        let (b0, b1) = (ch[x].0, ch[y - 1].0);
        let end = if y < ch.len() { ch[y].0 } else { w.w.len() };
        let (t, te) = (time(b0), time(b1));
        out.push(W { w: w.w[b0..end].into(), t, te, tw: te, lp: w.lp, ts: alloc::vec![(0, t)], join: k > 0 || w.join });
    }
}

pub fn spans(ws: &[W], mut from: f64, voiced: impl Fn(i64) -> Option<bool>) -> Vec<(f32, f32)> {
    let lag = lag();
    let mut out: Vec<(i64, i64)> = Vec::with_capacity(ws.len());
    for w in ws {
        let a0 = (((w.t - lag) / 0.04).round() as i64).max((from / 0.04).round() as i64);
        let mut b = ((w.tw.max(w.t) + 0.04 - lag) / 0.04).round() as i64;
        let mut a = a0;
        b = b.max(a + 1);
        #[cfg(feature = "std")]
        if std::env::var("TINYASR_NOTRIM").is_ok() {
            out.push((a, b));
            from = b as f64 * 0.04;
            continue;
        }
        while b - a > 1 && voiced(a) == Some(false) {
            a += 1;
        }
        while b - a > 1 && voiced(b - 1) == Some(false) {
            b -= 1;
        }
        out.push((a, b));
        from = b as f64 * 0.04;
    }
    for i in 1..out.len() {
        if out[i].0 - out[i - 1].1 <= 3 {
            out[i - 1].1 = out[i].0;
        }
    }
    out.into_iter().map(|(a, b)| ((a as f64 * 0.04) as f32, (b as f64 * 0.04) as f32)).collect()
}

#[cfg(feature = "std")]
fn lag() -> f64 {
    std::env::var("TINYASR_LAG").ok().and_then(|v| v.parse().ok()).unwrap_or(LAG)
}
#[cfg(not(feature = "std"))]
fn lag() -> f64 {
    LAG
}

pub fn heard_until(w: &mut W, t: f64) {
    w.tw = w.tw.max(t + lag() - 0.04);
}

const LAG: f64 = 0.32;

pub fn is_end(w: &str, lang: &LangInfo) -> bool {
    let w = w.strip_suffix(['"', '»']).unwrap_or(w);
    w.ends_with(['.', '?', '!', '…', '។', '؟']) || w.chars().next_back().is_some_and(|c| lang.ends.contains(c))
}

pub fn end_mark(lang: &crate::model::LangInfo) -> char {
    lang.full_stop
}

pub fn show_quotes(w: String, lang: &crate::model::LangInfo) -> String {
    match lang.quotes {
        Some((a, b)) if w.contains(['«', '»']) => w.replace('«', a.encode_utf8(&mut [0; 4])).replace('»', b.encode_utf8(&mut [0; 4])),
        _ => w,
    }
}

pub fn trim_trail<'a>(w: &'a str, lang: &LangInfo) -> &'a str {
    w.trim_end_matches(|c: char| matches!(c, ',' | ';' | ':' | '—' | '–' | '-' | '،' | '؛') || lang.trim.contains(c))
}

pub fn cap(w: &str) -> String {
    match w.char_indices().find(|(_, c)| c.is_alphanumeric()) {
        Some((i, c)) if c.is_alphabetic() => {
            let mut s = String::from(&w[..i]);
            s.extend(c.to_uppercase());
            s.push_str(&w[i + c.len_utf8()..]);
            s
        }
        _ => w.into(),
    }
}

pub fn norm(w: &str) -> String {
    w.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}

pub fn balance_quotes(ws: Vec<W>) -> Vec<W> {
    let edge = |s: &str, front: bool| -> usize {
        if front {
            s.char_indices().find(|(_, c)| c.is_alphanumeric()).map_or(s.len(), |(i, _)| i)
        } else {
            s.len() - s.char_indices().rev().find(|(_, c)| c.is_alphanumeric()).map_or(0, |(i, c)| i + c.len_utf8())
        }
    };
    let mut out: Vec<W> = ws
        .into_iter()
        .map(|mut w| {
            let n = edge(&w.w, true);
            w.w = crate::compat::cat2(&w.w[..n].replace('»', "«"), &w.w[n..]);
            let n = w.w.len() - edge(&w.w, false);
            w.w = crate::compat::cat2(&w.w[..n], &w.w[n..].replace('«', "»"));
            w
        })
        .collect();
    let mut open = Vec::new();
    for (i, w) in out.iter_mut().enumerate() {
        let mut t = String::new();
        for c in w.w.chars() {
            match c {
                '«' => {
                    open.push(i);
                    t.push(c);
                }
                '»' => {
                    if open.pop().is_some() {
                        t.push(c);
                    }
                }
                c => t.push(c),
            }
        }
        w.w = t;
    }
    for i in open {
        if let Some(k) = out[i].w.rfind('«') {
            out[i].w.replace_range(k..k + '«'.len_utf8(), "");
        }
    }
    out.retain(|w| !w.w.is_empty());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bq(s: &str) -> String {
        let ws = s.split(' ').map(|w| W { w: w.into(), ..W::default() }).collect();
        balance_quotes(ws).iter().map(|w| w.w.as_str()).collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn quotes() {
        assert_eq!(bq("Проект «Кто сверху"), "Проект Кто сверху");
        assert_eq!(bq("Фильм Одиссея» собрал"), "Фильм Одиссея собрал");
        assert_eq!(bq("фильм »Одиссея« собрал"), "фильм «Одиссея» собрал");
        assert_eq!(bq("«Да», сказал он"), "«Да», сказал он");
        assert_eq!(bq("сказал « да"), "сказал да");
    }

    #[test]
    fn caps() {
        assert_eq!(cap("20th"), "20th");
        assert_eq!(cap("«привет»"), "«Привет»");
        let ru = LangInfo::new("ru");
        assert!(is_end("конец.»", &ru) && is_end("да?", &ru) && !is_end("так,", &ru));
        let mut zh = LangInfo::new("zh");
        zh.ends = "。？！".into();
        zh.trim = "，、；：".into();
        assert!(is_end("好的。", &zh) && !is_end("好的。", &ru) && trim_trail("然后，", &zh) == "然后");
    }
}
