//! Font files that the reader brings.

/// What a font file holds, from its own table of characters: Android would
/// hide the gaps by taking the missing letters from another font.
#[derive(uniffi::Record, Debug)]
pub struct FontReport {
    pub name: String,
    pub latin: bool,
    /// With the letters for Sanskrit: ā, ṛ, ṣ and so on.
    pub roman: bool,
    pub devanagari: bool,
    pub tibetan: bool,
    pub chinese: bool,
    /// Some of the letters it lacks for Sanskrit in Roman letters.
    pub missing: String,
}

#[uniffi::export]
pub fn read_font(file: &[u8]) -> Option<FontReport> {
    let face = ttf_parser::Face::parse(file, 0).ok()?;
    let lacks = |c: &char| face.glyph_index(*c).is_none_or(|g| g.0 == 0);
    let has = |all: &str| !all.chars().any(|c| lacks(&c));
    let latin = !('A'..='Z').chain('a'..='z').any(|c| lacks(&c));
    let missing: String = "āīūṛṝḷṃḥṅñṭḍṇśṣĀĪŪṚṂḤṄÑṬḌṆŚṢ".chars().filter(lacks).collect();
    let name = face
        .names()
        .into_iter()
        .filter(|n| matches!(n.name_id, ttf_parser::name_id::FAMILY | ttf_parser::name_id::TYPOGRAPHIC_FAMILY))
        .filter_map(|n| n.to_string())
        .next()
        .unwrap_or_default();
    Some(FontReport {
        name,
        latin,
        roman: latin && missing.is_empty(),
        devanagari: has("अआइईउऊऋएऐओऔकखगघङचछजझञटठडढणतथदधनपफबभमयरलवशषसह\u{93e}\u{93f}\u{940}\u{94d}\u{902}\u{903}"),
        // With the letters below others
        tibetan: has("ཀཁགངཅཆཇཉཏཐདནཔཕབམཙཚཛཝཞཟའཡརལཤསཧཨ\u{f0b}\u{f0d}\u{f71}\u{f72}\u{f74}\u{f7a}\u{f7c}\u{f90}\u{fb1}\u{fb2}\u{fb3}"),
        chinese: has("佛說金剛般若波羅蜜經如是我聞一時在舍衛國祇樹給孤獨園"),
        missing,
    })
}
