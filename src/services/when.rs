//! "yarın 9:30 dişçi" gibi yazılardan zamanı ve metni ayırır. Türkçe ve
//! İngilizce birlikte anlaşılır; kalan sözcükler hatırlatıcının metnidir.

use super::find::fold;
use chrono::{Datelike, Days, Duration, NaiveDate, NaiveDateTime, NaiveTime, Timelike};

/// Saat söylenmezse.
const MORNING: (u32, u32) = (9, 0);

const WEEK: [[&str; 2]; 7] = [
    ["pazartesi", "monday"], ["sali", "tuesday"], ["carsamba", "wednesday"], ["persembe", "thursday"],
    ["cuma", "friday"], ["cumartesi", "saturday"], ["pazar", "sunday"],
];
const MONTHS: [[&str; 2]; 12] = [
    ["ocak", "january"], ["subat", "february"], ["mart", "march"], ["nisan", "april"], ["mayis", "may"],
    ["haziran", "june"], ["temmuz", "july"], ["agustos", "august"], ["eylul", "september"],
    ["ekim", "october"], ["kasim", "november"], ["aralik", "december"],
];

struct Word<'a> {
    raw: &'a str,
    /// Küçük harf, aksansız, noktalamasız ve kesme ekinden önceki parça.
    low: String,
    /// Kesme işaretinden sonraki ek: 9'da.
    tail: String,
    used: bool,
}

fn words(text: &str) -> Vec<Word<'_>> {
    text.split_whitespace().map(|raw| {
        let f = fold(raw.trim_matches([',', '.', ';', '!', '?']));
        let (low, tail) = f.split_once(['\'', '’']).unwrap_or((&f, ""));
        Word { raw, low: low.into(), tail: tail.into(), used: false }
    }).collect()
}

fn hm(h: u32, m: u32) -> Option<(u32, u32)> {
    (h < 24 && m < 60).then_some((h, m))
}

fn pair(s: &str, by: char) -> Option<(u32, u32)> {
    let (a, b) = s.split_once(by)?;
    (a.len() <= 2 && b.len() == 2).then_some(())?;
    Some((a.parse().ok()?, b.parse().ok()?))
}

/// 9:30, 5pm, 5:30pm. İkincisi saatin kesin olduğunu söyler.
fn time(s: &str) -> Option<((u32, u32), bool)> {
    for (end, noon) in [("am", 0), ("pm", 12)] {
        if let Some(n) = s.strip_suffix(end) {
            let (h, m) = pair(n, ':').or_else(|| Some((n.parse().ok()?, 0)))?;
            return ((1..=12).contains(&h)).then(|| hm(h % 12 + noon, m)).flatten().map(|t| (t, true));
        }
    }
    let (h, m) = pair(s, ':')?;
    // "09:30" ve "9:30" yazan sabahı kastediyor olabilir; başında sıfır varsa kesindir.
    hm(h, m).map(|t| (t, s.starts_with('0') || h > 12))
}

/// "5dk" gibi bitişikleri de tanır: miktar ve dakika karşılığı.
fn unit(s: &str) -> Option<i64> {
    Some(match s {
        "dk" | "dakika" | "dakikaya" | "min" | "mins" | "minute" | "minutes" | "m" => 1,
        "sa" | "saat" | "saate" | "hour" | "hours" | "hr" | "hrs" | "h" => 60,
        "gun" | "gune" | "day" | "days" => 24 * 60,
        "hafta" | "haftaya" | "week" | "weeks" => 7 * 24 * 60,
        _ => return None,
    })
}

fn amount(s: &str) -> Option<f64> {
    match s {
        "bir" | "a" | "an" | "one" => Some(1.0),
        "yarim" | "half" => Some(0.5),
        "iki" | "two" => Some(2.0),
        "uc" | "three" => Some(3.0),
        "bes" | "five" => Some(5.0),
        "on" | "ten" => Some(10.0),
        _ => s.replace(',', ".").parse().ok().filter(|n| (0.0..=100_000.0).contains(n)),
    }
}

/// "5 dk", "1 saat 20 dk", "5dk" … kaç sözcük ve kaç dakika.
fn span(w: &[Word]) -> Option<(usize, i64)> {
    let (mut i, mut total) = (0, 0.0);
    while let Some(x) = w.get(i) {
        let cut = x.low.find(|c: char| c.is_ascii_alphabetic()).unwrap_or(0);
        if cut > 0 && let (Some(n), Some(u)) = (amount(&x.low[..cut]), unit(&x.low[cut..])) {
            total += n * u as f64;
            i += 1;
            continue;
        }
        // "bir buçuk saat"
        let half = w.get(i + 1).is_some_and(|y| y.low == "bucuk");
        let (Some(n), Some(u)) = (amount(&x.low), w.get(i + 1 + usize::from(half)).and_then(|y| unit(&y.low))) else { break };
        let n = n + if half { 0.5 } else { 0.0 };
        i += usize::from(half);
        total += n * u as f64;
        i += 2;
    }
    (i > 0 && total >= 1.0).then_some((i, total.round() as i64))
}

struct Found {
    day: Option<NaiveDate>,
    time: Option<(u32, u32)>,
    /// Öğleden önce/sonra belli mi?
    exact: bool,
    after: Option<i64>,
}

fn mark(w: &mut [Word], from: usize, n: usize) {
    w[from..from + n].iter_mut().for_each(|w| w.used = true);
}

fn relative(w: &mut [Word], f: &mut Found) {
    for i in 0..w.len() {
        let lead = usize::from(w[i].low == "in");
        let Some((n, minutes)) = span(&w[i + lead..]) else { continue };
        let end = i + lead + n;
        let after = w.get(end).is_some_and(|x| matches!(x.low.as_str(), "sonra" | "sonraya" | "later"));
        // "5 dakikaya": ek, "sonra" yerine geçer. "2 saat yürü" ise zaman değildir.
        let into = matches!(w[end - 1].low.as_str(), "dakikaya" | "saate" | "gune" | "haftaya");
        if after || lead == 1 || into {
            mark(w, i, lead + n + usize::from(after));
            f.after = Some(minutes);
            return;
        }
    }
}

fn weekday(s: &str) -> Option<u32> {
    // Ekli halleri de: "cumaya", "salıdan". Uzun ad önce: "cumartesi" cuma değildir.
    let fits = |n: &str| s == n || s.strip_prefix(n).is_some_and(|e| matches!(e, "ye" | "ya" | "yi" | "ni" | "na" | "ne" | "gunu"));
    WEEK.iter().position(|n| n.iter().any(|n| fits(n))).map(|i| i as u32)
}

fn month(s: &str) -> Option<u32> {
    let fits = |n: &str| s == n || s.strip_prefix(n).is_some_and(|e| matches!(e, "ta" | "da" | "te" | "de" | "a" | "e"));
    MONTHS.iter().position(|n| n.iter().any(|n| fits(n)) || (s.len() == 3 && n[1].starts_with(s) && s != "mar"))
        .map(|i| i as u32 + 1)
}

/// Geçmiş gün gelecek yıla kayar.
fn coming(today: NaiveDate, m: u32, d: u32) -> Option<NaiveDate> {
    (today.year()..today.year() + 5).filter_map(|y| NaiveDate::from_ymd_opt(y, m, d)).find(|x| *x >= today)
}

fn day(w: &mut [Word], f: &mut Found, now: NaiveDateTime) {
    let today = now.date();
    for i in 0..w.len() {
        if w[i].used {
            continue;
        }
        let next = w.get(i + 1).map_or("", |x| x.low.as_str()).to_string();
        let number = |s: &str| s.trim_end_matches(|c: char| c.is_ascii_alphabetic()).parse::<u32>().ok().filter(|n| (1..=31).contains(n));
        let (d, n) = match w[i].low.as_str() {
            "bugun" | "today" => (Some(today), 1),
            "tonight" => {
                f.time.get_or_insert((20, 0));
                f.exact = true;
                (Some(today), 1)
            }
            "yarin" | "yarina" | "tomorrow" => (Some(today + Days::new(1)), 1),
            "obur" if next == "gun" => (Some(today + Days::new(2)), 2),
            "haftaya" | "next" => match weekday(&next) {
                // Haftaya salı: gelecek haftanın salısı.
                Some(d) => (Some(today + Days::new(u64::from(7 - today.weekday().num_days_from_monday() + d))), 2),
                None if w[i].low == "haftaya" => (Some(today + Days::new(7)), if next == "bugun" { 2 } else { 1 }),
                None if next == "week" => (Some(today + Days::new(7)), 2),
                None => continue,
            },
            s => {
                if let Some(d) = weekday(s) {
                    let ahead = (d + 7 - today.weekday().num_days_from_monday()) % 7;
                    // Bugünün adı söylendiyse ve saat geçtiyse aşağıda bir hafta kayar.
                    (Some(today + Days::new(ahead.into())), 1 + usize::from(next == "gunu"))
                } else if let (Some(d), Some(m)) = (number(s), month(&next)) {
                    (coming(today, m, d), 2)
                } else if let (Some(m), Some(d)) = (month(s).filter(|_| MONTHS.iter().any(|n| s.starts_with(&n[1][..3]))), number(&next)) {
                    (coming(today, m, d), 2)
                } else if let Some((d, m, y)) = numeric(s) {
                    (match y { Some(y) => NaiveDate::from_ymd_opt(y, m, d), None => coming(today, m, d) }, 1)
                } else {
                    continue;
                }
            }
        };
        if d.is_some() {
            // İngilizce "on monday" içindeki "on"; Türkçe "on" sayıdır ve tarihten önce gelmez.
            let lead = i > 0 && w[i - 1].low == "on" && !w[i - 1].used;
            mark(w, i - usize::from(lead), n + usize::from(lead));
            f.day = d;
            return;
        }
    }
}

/// 25.12, 25/12, 25.12.2027. "9.30" ay olamayacağı için tarih değildir.
fn numeric(s: &str) -> Option<(u32, u32, Option<i32>)> {
    let p: Vec<&str> = s.split(['.', '/']).collect();
    if !(2..=3).contains(&p.len()) || p[..2].iter().any(|x| x.is_empty() || x.len() > 2) {
        return None;
    }
    let (d, m) = (p[0].parse().ok()?, p[1].parse().ok()?);
    let y = match p.get(2) {
        Some(y) if y.len() == 4 => Some(y.parse().ok()?),
        Some(_) => return None,
        None => None,
    };
    NaiveDate::from_ymd_opt(y.unwrap_or(2028), m, d).map(|_| (d, m, y))
}

fn clock(w: &mut [Word], f: &mut Found) {
    for i in 0..w.len() {
        if w[i].used {
            continue;
        }
        let part = |s: &str| match s {
            "sabah" | "morning" => Some((MORNING.0, 0)),
            "oglen" | "ogle" | "noon" => Some((12, 12)),
            "aksam" | "aksama" | "evening" => Some((20, 12)),
            "gece" => Some((23, 12)),
            _ => None,
        };
        let s = w[i].low.clone();
        let next = w.get(i + 1).filter(|x| !x.used).map(|x| x.low.clone()).unwrap_or_default();
        let half = |k: usize| w.get(k).is_some_and(|x| matches!(x.low.as_str(), "bucuk" | "bucukta"));
        let bare = |s: &str| s.parse::<u32>().ok().filter(|h| *h < 24 && s.len() <= 2);
        let dotted = |s: &str| pair(s, '.').and_then(|(h, m)| hm(h, m));

        // Gün parçası ve ardından saat: "akşam 8", "akşam 8 buçukta", "öğleden sonra 3".
        let (from, base) = if s == "ogleden" && next == "sonra" { (i + 2, Some((15, 12))) } else { (i + 1, part(&s)) };
        if let Some((alone, add)) = base {
            let at = from + usize::from(w.get(from).is_some_and(|x| x.low == "saat"));
            let number = w.get(at).filter(|x| !x.used).and_then(|x| time(&x.low).map(|t| t.0).or_else(|| bare(&x.low).map(|h| (h, 0))).or_else(|| dotted(&x.low)));
            f.exact = true;
            if let Some((h, m)) = number {
                let half = half(at + 1);
                // "gece 1" gerçekten 01:00'dir.
                let h = if add == 12 && h < 12 && !(s == "gece" && h < 6) { h + 12 } else { h };
                f.time = Some((h, if half { 30 } else { m }));
                mark(w, i, at + 1 + usize::from(half) - i);
            } else {
                f.time = Some((alone, 0));
                // "akşam yemeği" metinde kalsın; tek başına zaman bildiriyorsa da okunur.
                if s == "ogleden" { mark(w, i, 2) }
            }
            return;
        }
        if let Some((t, exact)) = time(&s) {
            let lead = usize::from(i > 0 && !w[i - 1].used && matches!(w[i - 1].low.as_str(), "saat" | "at"));
            mark(w, i - lead, 1 + lead);
            // "5:30 pm" ayrı yazılmış olabilir.
            let pm = matches!(next.as_str(), "am" | "pm") && t.0 <= 12;
            if pm { mark(w, i + 1, 1) }
            f.time = Some(if pm { (t.0 % 12 + if next == "pm" { 12 } else { 0 }, t.1) } else { t });
            f.exact = exact || pm;
            return;
        }
        let marked = matches!(s.as_str(), "saat" | "at");
        let k = i + usize::from(marked);
        let Some(x) = w.get(k).filter(|x| !x.used) else { continue };
        let says = marked || matches!(x.tail.as_str(), "da" | "de" | "ta" | "te" | "ya" | "ye" | "a" | "e");
        let half = half(k + 1);
        if let Some(t) = bare(&x.low).map(|h| (h, 0)).filter(|_| says || half)
            // Noktalı saat ("10.45") günün yanında tek başına da saattir.
            .or_else(|| dotted(&x.low).filter(|_| says || half || f.day.is_some())) {
            f.time = Some((t.0, if half { 30 } else { t.1 }));
            f.exact = t.0 > 12 || x.low.starts_with('0');
            mark(w, i, k - i + 1 + usize::from(half));
            return;
        }
    }
}

#[derive(Debug, PartialEq)]
pub struct Plan {
    pub at: NaiveDateTime,
    pub text: String,
}

/// `day`: takvimde seçili gün; yazıda gün yoksa kullanılır. Zaman
/// anlaşılmazsa veya geçmişteyse `None`.
pub fn parse(text: &str, now: NaiveDateTime, chosen: Option<NaiveDate>) -> Option<Plan> {
    let mut w = words(text);
    let mut f = Found { day: None, time: None, exact: false, after: None };
    relative(&mut w, &mut f);
    if f.after.is_none() {
        day(&mut w, &mut f, now);
        clock(&mut w, &mut f);
    }
    let named = f.day.is_some();
    let on = f.day.or(chosen);
    let at = match (f.after, on, f.time) {
        (Some(m), ..) => (now + Duration::seconds(m * 60 + 30)).with_second(0)?.with_nanosecond(0)?,
        (None, None, None) => return None,
        (None, Some(d), t) => {
            let (h, m) = t.unwrap_or(MORNING);
            let at = d.and_time(NaiveTime::from_hms_opt(h, m, 0)?);
            let later = at + Duration::hours(12);
            // "bugün 5'te" öğleden sonra yazıldıysa 17:00'dir.
            if at > now { at }
            else if d == now.date() && named && w.iter().any(|x| x.used && weekday(&x.low).is_some()) { at + Duration::days(7) }
            else if d == now.date() && t.is_some() && !f.exact && h < 12 && later > now { later }
            else { return None }
        }
        (None, None, Some((h, m))) => {
            let at = now.date().and_time(NaiveTime::from_hms_opt(h, m, 0)?);
            let later = at + Duration::hours(12);
            if at > now { at }
            else if !f.exact && h < 12 && later > now { later }
            else { at + Duration::days(1) }
        }
    };
    let text = w.iter().filter(|w| !w.used).map(|w| w.raw).collect::<Vec<_>>().join(" ");
    Some(Plan { at, text })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-12-23 Çarşamba, 14:10.
    fn now() -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, 23).unwrap().and_hms_opt(14, 10, 0).unwrap()
    }

    fn check(list: &[(&str, &str, &str)]) {
        for (text, at, rest) in list {
            let p = parse(text, now(), None).unwrap_or_else(|| panic!("anlaşılmadı: {text}"));
            assert_eq!((p.at.format("%m-%d %H:%M").to_string().as_str(), p.text.as_str()), (*at, *rest), "{text}");
        }
    }

    #[test]
    fn sure_verilen() {
        check(&[
            ("5 dk sonra çay", "12-23 14:15", "çay"),
            ("çayı 5dk sonra kapat", "12-23 14:15", "çayı kapat"),
            ("1 saat 20 dakika sonra fırın", "12-23 15:30", "fırın"),
            ("yarım saat sonra ara", "12-23 14:40", "ara"),
            ("bir buçuk saat sonra ilaç", "12-23 15:40", "ilaç"),
            ("2 gün sonra kargo", "12-25 14:10", "kargo"),
            ("10 dakikaya çıkıyoruz", "12-23 14:20", "çıkıyoruz"),
            ("in 5 min tea", "12-23 14:15", "tea"),
            ("tea in an hour", "12-23 15:10", "tea"),
        ]);
    }

    #[test]
    fn gun_ve_saat() {
        check(&[
            ("yarın 9:30 dişçi", "12-24 09:30", "dişçi"),
            ("Yarın saat 9'da Dişçi randevusu", "12-24 09:00", "Dişçi randevusu"),
            ("yarın dişçi", "12-24 09:00", "dişçi"),
            ("öbür gün 10.45 toplantı", "12-25 10:45", "toplantı"),
            ("cuma 16:00 rapor", "12-25 16:00", "rapor"),
            ("Pazartesiye ödev", "12-28 09:00", "ödev"),
            ("haftaya salı saat 11 servis", "12-29 11:00", "servis"),
            ("çarşamba 9:00 çöp", "12-30 09:00", "çöp"),
            ("25 aralık 18:00 yemek", "12-25 18:00", "yemek"),
            ("3 ocak doğum günü", "01-03 09:00", "doğum günü"),
            ("25.12 hediye", "12-25 09:00", "hediye"),
            ("tomorrow at 5pm call mum", "12-24 17:00", "call mum"),
            ("on friday 9:15 standup", "12-25 09:15", "standup"),
            ("december 31 party", "12-31 09:00", "party"),
        ]);
    }

    #[test]
    fn yalniz_saat() {
        check(&[
            ("saat 5'te market", "12-23 17:00", "market"),
            ("18:30 maç", "12-23 18:30", "maç"),
            ("9:00 spor", "12-23 21:00", "spor"),
            ("09:00 spor", "12-24 09:00", "spor"),
            ("akşam 8 buçukta film", "12-23 20:30", "film"),
            ("sabah 7 koşu", "12-24 07:00", "koşu"),
            ("yarın akşam yemeği hazırla", "12-24 20:00", "akşam yemeği hazırla"),
            ("öğleden sonra 3 toplantı", "12-23 15:00", "toplantı"),
        ]);
    }

    #[test]
    fn sayilar_metinde_kalir() {
        check(&[
            ("yarın 3 ekmek al", "12-24 09:00", "3 ekmek al"),
            ("yarın 2 saat yürü", "12-24 09:00", "2 saat yürü"),
        ]);
    }

    #[test]
    fn anlasilmayan_ve_gecmis() {
        for s in ["", "süt al", "bugün 09:00 geç kaldı", "3 ekmek"] {
            assert_eq!(parse(s, now(), None), None, "{s}");
        }
        let day = NaiveDate::from_ymd_opt(2027, 1, 5);
        let p = parse("süt al", now(), day).unwrap();
        assert_eq!((p.at.to_string().as_str(), p.text.as_str()), ("2027-01-05 09:00:00", "süt al"));
        assert_eq!(parse("süt 18:00", now(), day).unwrap().at.to_string(), "2027-01-05 18:00:00");
    }
}
