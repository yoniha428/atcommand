use crate::judge::{Judge, atcoder::AtCoder, detect_judge};
use anyhow::Result;

// clapの引数になっているのはcontest_nameとlang
// pathとlanguage_idは、lib.rs側がlangとconfigから出している
pub fn add_contest(target: &str, lang: Option<String>) -> Result<()> {
    let judge = detect_judge(target)?;
    match judge {
        Judge::AtCoder => {
            let atcoder = AtCoder::new()?;
            atcoder.add_contest(target, lang)
        }
        Judge::Codeforces => {
            todo!()
        }
        Judge::Yukicoder => {
            todo!()
        }
    }
}
