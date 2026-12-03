use super::*;

#[test]
fn keeps_at_most_fifty_in_order() {
    let mut m = Messages::new();
    for i in 0..60 {
        m.info(format!("m{i}"));
    }
    assert_eq!(m.len(), MAX_MESSAGES);
    let texts: Vec<&str> = m.iter().map(|x| x.text.as_str()).collect();
    assert_eq!(texts.first().copied(), Some("m10"));
    assert_eq!(texts.last().copied(), Some("m59"));
}

#[test]
fn levels_and_clear() {
    let mut m = Messages::new();
    assert!(m.is_empty());
    m.info("a");
    m.warn("b");
    m.error("c");
    let levels: Vec<Level> = m.iter().map(|x| x.level).collect();
    assert_eq!(levels, vec![Level::Info, Level::Warning, Level::Error]);
    m.clear();
    assert!(m.is_empty());
}

#[test]
fn alpha_curve() {
    assert_eq!(alpha_for_age(Duration::ZERO), Some(1.0));
    assert_eq!(alpha_for_age(Duration::from_millis(2400)), Some(1.0));
    let mid = alpha_for_age(Duration::from_millis(2750)).unwrap();
    assert!(mid > 0.0 && mid < 1.0);
    let later = alpha_for_age(Duration::from_millis(2900)).unwrap();
    assert!(later < mid);
    assert_eq!(alpha_for_age(Duration::from_secs(3)), None);
    assert_eq!(alpha_for_age(Duration::from_secs(10)), None);
}

#[test]
fn visible_filters_expired_and_limits() {
    let mut m = Messages::new();
    let now = Instant::now();
    for i in 0..8u64 {
        m.info(format!("m{i}"));
    }
    for (i, item) in m.items.iter_mut().enumerate() {
        item.created = if i == 0 {
            now - Duration::from_secs(10)
        } else {
            now - Duration::from_millis(100 * (8 - i as u64))
        };
    }
    let texts: Vec<&str> = m.visible_at(now).map(|(x, _)| x.text.as_str()).collect();
    assert_eq!(texts, vec!["m3", "m4", "m5", "m6", "m7"]);
    // 2.85 s later only m7 (2.95 s old) is still alive.
    let late = now + Duration::from_millis(2850);
    let texts: Vec<&str> = m.visible_at(late).map(|(x, _)| x.text.as_str()).collect();
    assert_eq!(texts, vec!["m7"]);
}
