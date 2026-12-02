use anyhow::Result;
use std::path::PathBuf;

use crate::judge::{Judge, atcoder::AtCoder};

pub fn submit(path: PathBuf) -> Result<()> {
    // 当然分岐が必要だがとりあえずAtCoderにしておく
    // infoに追加する形になると思う
    let judge = Judge::AtCoder;
    match judge {
        Judge::AtCoder => {
            let atcoder = AtCoder::new()?;
            atcoder.submit(path)
        }
        _ => todo!(),
    }
}
