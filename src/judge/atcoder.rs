use crate::contest::{ContestInfo, ProblemInfo};
use crate::{config, util};
use anyhow::{Context, Result, anyhow, bail, ensure};
use reqwest::blocking::Client;
use reqwest::header::{HeaderMap, HeaderValue};
use scraper::Selector;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::str::FromStr;
use std::{fs, path::Path, thread, time::Duration};
use url::Url;

#[derive(Serialize, Deserialize)]
struct AtCoderSession {
    // AtCoderのセッション情報の型
    revel_session: String,
}

pub struct AtCoder {
    base_url: Url,
    client: reqwest::blocking::Client,
}

impl AtCoder {
    pub fn new() -> Result<Self> {
        let session = Self::load_session()?;
        let mut headers = HeaderMap::new();
        let mut value = HeaderValue::from_str(&format!("REVEL_SESSION={}", session.revel_session))?;
        value.set_sensitive(true);
        headers.insert(reqwest::header::COOKIE, value);
        Ok(Self {
            base_url: Url::from_str("https://atcoder.jp").unwrap(),
            client: Client::builder()
                .default_headers(headers)
                .user_agent("atcommand/0.1 (https://github.com/yoniha428/atcommand)")
                .build()?,
        })
    }

    pub fn add_contest(&self, contest_name: &str, lang: Option<String>) -> Result<()> {
        let contest_name = &Self::parse_contest_id(contest_name)?;
        let (path, language_id) = config::lang_path_id(lang)?;
        // 問題の名前とURLを取得する
        let problems = self.fetch_problem_urls(contest_name)?;

        // コンテストのディレクトリのパスを作成する
        let contest_path = format!("./{}", contest_name);
        let contest_path = Path::new(&contest_path);

        // もうあるならエラー
        ensure!(
            !contest_path.exists(),
            "Directory {} already exists.",
            contest_path.to_string_lossy()
        );

        // ディレクトリ作成
        util::ensure_dir(contest_path)?;

        // テンプレートのコードを取得する
        let template_code = fs::read(&path).with_context(|| {
            format!(
                "Failed to read template code from {}",
                path.to_string_lossy()
            )
        })?;
        let template_code = String::from_utf8_lossy(&template_code);

        for (problem_name, problem_url) in problems.iter() {
            // 入出力をフェッチする
            let (inputs, outputs) = self.fetch_problem_samples(problem_url)?;

            // 問題ごとのパスを取得し、入出力のディレクトリを作成する
            let problem_path = contest_path.join(problem_name);
            let in_path = problem_path.join("in");
            util::ensure_dir(&in_path)?;
            let out_path = problem_path.join("out");
            util::ensure_dir(&out_path)?;

            // テンプレートを書き込む
            let code_path = problem_path.join(
                path.file_name()
                    .context("Template file's path is a directory.")?,
            );
            util::echo(&template_code, &code_path)?;

            // 入出力例を書き込む
            for (index, input) in inputs.iter().enumerate() {
                let file_name = (index + 1).to_string() + ".txt";
                let file_path = &in_path.join(file_name);
                util::echo(input, file_path)?;
            }

            for (index, input) in outputs.iter().enumerate() {
                let file_name = (index + 1).to_string() + ".txt";
                let file_path = &out_path.join(file_name);
                util::echo(input, file_path)?;
            }
        }

        // contest.tomlを作成する
        let info = ContestInfo {
            submit_url: self
                .base_url
                .join(&format!("contests/{contest_name}/submit"))?
                .to_string(),
            language_id: language_id.to_owned(),
            problem_infos: problems
                .iter()
                .map(|(task_name, url)| ProblemInfo {
                    short_name: task_name.clone(),
                    full_name: url.as_str().rsplit('/').next().unwrap_or("").into(),
                })
                .collect(),
        };
        let info_path = contest_path.join("contest.toml");
        let toml = toml::to_string_pretty(&info).context("Failed to parse config to toml.")?;
        fs::write(&info_path, toml).with_context(|| {
            format!(
                "Failed to write config.toml to {}",
                info_path.to_string_lossy()
            )
        })?;
        Ok(())
    }

    pub fn submit(&self, path: PathBuf) -> Result<()> {
        // コードを取得する
        let code = fs::read_to_string(&path)?;

        // contest.tomlを取得する
        let info_path = path
            .parent()
            .and_then(|path| path.parent())
            .ok_or(anyhow!("Contest folder not found"))?
            .join("contest.toml");
        let info =
            fs::read_to_string(info_path).context("contest.toml not found. Check -p option.")?;
        let info: ContestInfo =
            toml::from_str(&info).context("Failed to convert contest information from toml.")?;

        // WebClientを作り、csrf_tokenを取得する
        let client = &self.client;
        let res = client
            .get(&info.submit_url)
            .send()
            .context("Failed to open submission page.")?;

        if res.url().as_str().contains("login") {
            bail!(r#"You need to login to submit. See `atc config cookie-dir`"#);
        }

        let text = res.text()?;
        let html = scraper::Html::parse_document(&text);
        let selector = Selector::parse(r#"input[name="csrf_token"]"#).unwrap();
        let token = html
            .select(&selector)
            .next()
            .and_then(|el| el.value().attr("value"))
            .context("csrf_token not found.")?;

        // 問題名(フル)を取得する
        let short_name = path
            .parent()
            .context("Cannot open the parent directory. Check -p option.")?
            .file_name()
            .ok_or(anyhow!("Directory name not found. Check -p option"))?
            .to_string_lossy()
            .into_owned();
        let full_name = &info
            .problem_infos
            .iter()
            .find(|problem_info| problem_info.short_name == short_name)
            .context("contest.toml does not have the infomation of the problem.")?
            .full_name;

        // パラメータをまとめて送信
        let params = [
            ("data.TaskScreenName", full_name),
            ("data.LanguageId", &info.language_id),
            ("sourceCode", &code),
            ("csrf_token", &token.into()),
        ];
        let res = client
            .post(&info.submit_url)
            .form(&params)
            .send()
            .context("Failed to post your code.")?;

        let url = res.url().as_str().to_owned();
        let text = res.text()?;

        // Permisson deniedでもNot Foundを含んでしまうので、先に検出
        if text.contains("Permission") {
            bail!("Permission denied. (Not registered or Not started yet?)");
        }
        if text.contains("Not Found") {
            bail!("Submit url not found. See contest.toml");
        }

        if url.contains("submissions") {
            open::that(url)?;
            Ok(())
        } else {
            bail!("Failed to submit. (Not in contest?)")
        }
    }

    fn load_session() -> Result<AtCoderSession> {
        let session_path = config::data_dir()?;
        util::ensure_dir(&session_path)?;
        let session_path = session_path.join("atcoder.toml");
        util::write_if_empty(
            &session_path,
            &toml::to_string(&AtCoderSession {
                revel_session: "".to_owned(),
            })
            .unwrap(),
        )?;
        let session = fs::read_to_string(&session_path)?;
        let session: AtCoderSession = toml::from_str(&session).context(
            "Failed to load AtCoder cookie. Please check atcoder.toml in data directory of atcommand.",
        )?;

        if session.revel_session.is_empty() {
            eprintln!(
                "Warning: AtCoder session is empty. Please check atcoder.toml in data directory of atcommand."
            );
        }

        Ok(session)
    }

    fn parse_contest_id(target: &str) -> Result<String> {
        match Url::parse(target) {
            Ok(url) => {
                ensure!(
                    url.host_str() == Some("atcoder.jp"),
                    "Expected an AtCoder contest URL."
                );

                let mut segments = url.path_segments().context("Invalid AtCoder URL.")?;

                ensure!(
                    segments.next() == Some("contests"),
                    "URL must be an AtCoder contest URL."
                );

                let id = segments
                    .next()
                    .filter(|segment| !segment.is_empty())
                    .context("Contest ID not found in URL.")?;

                Ok(id.to_owned())
            }
            Err(url::ParseError::RelativeUrlWithoutBase) => {
                ensure!(
                    !target.is_empty()
                        && target != "."
                        && target != ".."
                        && !target.contains('/')
                        && !target.contains('\\'),
                    "Expected a contest ID or an AtCoder contest URL."
                );

                Ok(target.to_owned())
            }
            Err(err) => Err(err.into()),
        }
    }

    fn fetch_problem_urls(&self, contest_name: &str) -> Result<Vec<(String, Url)>> {
        let url = self
            .base_url
            .join(&format!("contests/{contest_name}/tasks"))?;
        let document = self.fetch_document(&url)?;
        let text = document.html();
        if !(text.contains("Sign Out") || text.contains("ログアウト")) {
            eprintln!("Not logged in. (Session expired?)");
        }

        let tr_selector = Selector::parse("table tbody tr").unwrap();
        let td_selector = Selector::parse("td").unwrap();
        let a_selector = Selector::parse("a").unwrap();

        let urls = document
            .select(&tr_selector)
            .filter_map(|tr| {
                let tds: Vec<_> = tr.select(&td_selector).collect();
                if tds.len() < 2 {
                    return None;
                }

                // 1列目: 問題記号 (A, B, C...)
                let label = tds[0]
                    .select(&a_selector)
                    .next()?
                    .inner_html()
                    .to_ascii_lowercase();

                // 2列目: タイトル + URL
                let a = tds[1].select(&a_selector).next()?;
                let href = a.value().attr("href")?;

                let full_url = self.base_url.join(href).ok()?;

                Some((label, full_url))
            })
            .collect();
        Ok(urls)
    }
    fn fetch_problem_samples(&self, url: &Url) -> Result<(Vec<String>, Vec<String>)> {
        let document = self.fetch_document(url)?;

        // 入出力例をフィルター
        let section_selector = Selector::parse("div.part > section").unwrap();
        let h3_selector = Selector::parse("h3").unwrap();
        let pre_selector = Selector::parse("pre").unwrap();
        let elements = document.select(&section_selector);
        let inputs: Vec<String> = elements
            .clone()
            .filter_map(|element| {
                let h3 = element.select(&h3_selector).next()?.inner_html();
                if !h3.starts_with("入力例") {
                    return None;
                }
                let pre = element.select(&pre_selector).next()?.inner_html();
                let pre = html_escape::decode_html_entities(&pre).into_owned();
                Some(pre)
            })
            .collect();
        let outputs: Vec<String> = elements
            .filter_map(|element| {
                let h3 = element.select(&h3_selector).next()?.inner_html();
                if !h3.starts_with("出力例") {
                    return None;
                }
                let pre = element.select(&pre_selector).next()?.inner_html();
                let pre = html_escape::decode_html_entities(&pre).into_owned();
                Some(pre)
            })
            .collect();
        if inputs.len() == outputs.len() {
            Ok((inputs, outputs))
        } else {
            Err(anyhow!("Length of inputs and outputs are not same."))
        }
    }
    fn fetch_document(&self, url: &Url) -> Result<scraper::Html> {
        let client = &self.client;
        for i in 0..5 {
            let response = client.get(url.as_str()).send()?;
            if response.status().is_success() {
                let body = response.text()?;
                return Ok(scraper::Html::parse_document(&body));
            }
            // ここにいる時点でエラーが出ている
            // 429以外ならエラー
            ensure!(
                response.status() == 429,
                "Failed to fetch URL {}. Status is {}, body is\n{}",
                url,
                response.status(),
                response.text()?
            );
            thread::sleep(Duration::from_millis(300 * (1 << i)));
        }
        bail!("Failed to fetch {} after retries.", url);
    }
}
