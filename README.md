# atcommand
atcommandは、[AtCoder](https://atcoder.jp/)用非公式Rust製CLIツールです。

- コンテスト名を指定し、テストケースを取得したりテンプレートをコピーしたりする
- 取得したテストケースを自動で実行し判定する
- コンテストにコードを提出する(コンテスト開催中のみ)

ができます。

## インストール
Releaseタブを開き、お好きな方法でインストールしてください。
バイナリを(shellなど、あるいは直接)インストールしたり、`cargo`がある環境なら`cargo install atcommand`したりできます。

## 使い方
```shell
# C++の場合
atc config add-lang --lang cpp --path ./template/main.cpp --atcoder-language-id 6017  # 言語ごとのテンプレートを追加
atc add abc001 # ./abc001にa/main.cpp, a/in/1.txt, a/out/1.txt, contest.tomlなどを作成
code ./abc001/a/main.cpp # コードを書く
g++ ./abc001/a/main.cpp -o ./abc001/a/a.out # コンパイル(言語により不要)
atc test -e ./abc001/a/a.out -d ./abc001/a # コマンドとディレクトリを指定してテスト
atc submit ./abc001/a/main.cpp # 提出(コンテスト中のみ)

# Pythonの場合
atc config add-lang --lang python --path ./template/main.py # 言語ごとのテンプレートを追加
atc config default-lang python # デフォルトの言語を設定(add時に指定もできます)
atc add abc002 # ./abc002にa/main.py, a/test/01-in.txt, a/test/01-out.txt, a/problem.tomlなどを作成
code ./abc002/a/main.py # コードを書く
atc test -e "python3 ./abc002/a/main.py" -d ./abc002/a # コマンドとディレクトリを指定してテスト
atc submit ./abc001/a/main.py # 提出(コンテスト中のみ)

atc --help # ヘルプ(各サブコマンドに対しても実行できます)
```

## ジャッジごとの認証設定
使用するジャッジ・コマンドによって、CookieやAPIキーなどの設定が必要なことがあります。

各ジャッジに対して`atc add`や`atc submit`コマンドを初めて叩いた時点で、atcommand用のデータディレクトリに`{ジャッジ名}.toml`が追加されます。
`atcoder.toml`などです。データディレクトリは`atc config cookie-dir`でパスを確認できます。

各ジャッジの設定方法は以下の通りです。

### AtCoder

- **必要な情報:** Cookie（`REVEL_SESSION`）
- **設定ファイル:** `atcoder.toml`
- **ファイルが作成されるタイミング:** AtCoderのコンテストや問題に対する`atc add`または`atc submit`の実行時
- **設定方法:** `atcoder.toml`は生成時`revel_session = ""`となっているので、AtCoderのCookieから`REVEL_SESSION`の値を取得し、ここに入力します。

`REVEL_SESSION`の値の取得方法はブラウザによって異なりますが、例えばChromeなら、デベロッパーツール → アプリケーション → Cookie → https://atcoder.jp/ → REVEL_SESSION に値があります。

## ジャッジごとの言語ID
テンプレートのデータには、ジャッジごとの言語を設定することができます。言語IDと上記認証の設定が完了すると`atc submit`が可能になります。

言語IDの設定は、テンプレートの追加時に`atc config add-lang --{ジャッジ名}-language-id {言語ID}`とするか、`atc config config-dir`にある`config.toml`の該当するテンプレートに`{ジャッジ名}_language_id = "{言語ID}"`とすることで設定できます。

例えばAtCoderだと、`atc config add-lang --lang cpp --path /path/to/template/main.cpp --atcoder-language-id 6017`とするか、
```toml
[[templates]]
lang = "cpp"
path = "/home/yoniha/projects/compete/main.cpp"
default = true
atcoder_language_id = "6017"
```
とします。

各ジャッジにおける言語IDの取得方法は以下の通りです。

### AtCoder
1. アドレスバーに`view-source:https://atcoder.jp/contests/abc001/tasks/abc001_1`と入力しアクセスする
2. 使いたい言語の名前で検索する(C++など)
3. `<option value="6001" ...`などとなっていて、valueの中身が言語ID

## ツールの現状、今後について
現在このツールはベータ版です。
破壊的な仕様変更があるかもしれませんが、ユーザーに影響する場合は変更に対応するスクリプトなどを配布予定です。

今後、AtCoder以外のジャッジにも対応予定です。