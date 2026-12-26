# 물결 · 착시 이미지 만들기

**주의: 이 무늬는 어지러움을 유발할 수 있습니다.** 눈이 피로하거나 불편하면 즉시 감상을 멈추세요.

사진이나 포스터를 여러 색의 곡선으로 바꿉니다. 결과는 움직임이 없는 PNG입니다. 모든 처리는 이 컴퓨터에서 이루어집니다.

## Windows에서 시작하기

1. 저장소 루트에서 `cargo run --release --locked -p sai`를 실행하세요. Windows 64비트, 맑은 고딕, OpenGL을 지원하는 그래픽 드라이버를 권장합니다.
2. 주의 문구를 읽고 **확인하고 예제 보기**를 누르세요. 해와 언덕이 있는 포스터가 나옵니다.
3. **이미지 · 프로젝트 열기**를 누르거나 PNG, JPG, JSON을 창에 끌어 놓으세요. 이미지의 가로와 세로는 각각 256~4096픽셀이어야 합니다.
4. **착시 / 원본 / 대칭 비교**로 차이를 보세요. **F11**은 그림만 크게 보여 줍니다. 다시 F11, Esc 또는 그림 클릭으로 돌아옵니다.
5. **PNG 내보내기**로 결과를 저장하세요. 대칭 비교를 선택하면 대칭 그림이 저장됩니다. 원본 보기는 미리보기만 바꿉니다. 저장할 그림 종류는 오른쪽 아래에 표시됩니다.

화면 너비의 절반 정도 떨어져 한 점을 오래 응시하지 말고 그림 여기저기로 시선을 옮겨 보세요. 착시가 보이지 않는 사람도 있습니다.

## 원하는 결과에 맞추기

- **효과가 약할 때:** 큰 색면이 있는 그림으로 시작하세요. 무늬 크기를 조금 키우거나 세부 묘사를 줄여 보세요. 너무 큰 무늬는 짧은 경로를 지워 회색 빈틈을 만듭니다.
- **흐름:** 둥근 물체에는 ‘경계를 따라’, 방사형에는 ‘경계를 가로질러’, 길쭉한 물체에는 ‘모양의 긴 축을 따라’를 먼저 시험해 보세요.
- **일부만 뒤집기:** 기본 보기에서 영역을 클릭하세요. 원본을 보며 클릭해도 됩니다. 같은 곳을 다시 클릭하면 되돌아갑니다. 영역 분할이나 마스크를 바꾸면 개별 반전은 초기화됩니다.
- **마스크:** ‘세부 설정 · 마스크’에서 원본과 같은 크기의 이미지를 여세요. 같은 색으로 상하좌우가 연결된 부분을 한 영역으로 봅니다. 경계가 선명한 단색 PNG가 좋습니다. 마스크의 색이 아니라 원본의 색으로 그립니다.
- **저장:** 긴 변을 최대 8192픽셀로 정할 수 있습니다. 인쇄 크기와 해상도는 인쇄 프로그램에서 지정하세요. sRGB 파일이며 CMYK 변환은 하지 않습니다.
- **프로젝트:** JSON에는 설정, 시드, 원본과 마스크의 경로가 들어갑니다. 이미지 데이터 자체는 들어가지 않습니다. 폴더를 옮길 예정이라면 원본과 마스크가 들어 있는 폴더에 프로젝트를 저장하고 함께 옮기세요.

## 예제

- `poster.json` — 내장 포스터로 다시 계산할 수 있는 프로젝트입니다.
- [비대칭 결과](figures/poster.png) / [대칭 비교](figures/symmetric.png) — 같은 포스터를 변환한 결과입니다.
- [원형 유선](figures/manual.png) — 서로 이웃한 원의 방향이 반대인 수동 벡터장 예제입니다.

## 명령줄

`cargo build --release --locked --workspace` 실행 후 `target/release` 폴더에서 PowerShell을 열고 실행하세요. 같은 이름의 기존 결과는 교체되므로 새 파일 이름을 사용하세요.

```powershell
.\sai-cli.exe --help
.\sai-cli.exe ..\..\poster.json -o 다시만든포스터.png
.\sai-cli.exe 사진.jpg --flow along --size 4096 -o 결과.png --save-project project.json
.\sai-cli.exe project.json --symmetric -o 비교.png
.\sai-cli.exe 사진.jpg --mask 영역.png --flow shape --flip 0,2 -o 모양.png
.\sai-cli.exe --manual --size 1536 -o 회전.png
.\sai-cli.exe --rgb 30,60,160
```

`--flow`는 `along`(경계와 평행), `across`(경계와 수직), `shape`(긴 축)입니다. `--flip`의 첫 영역 번호는 0이며 화면에는 1로 표시합니다. `--width`는 짧은 변 대비 비율이고 `--segment`는 선 폭의 배수입니다.

## 소스에서 실행

Rust 1.95 이상, 에디션 2024. Windows에서는 MSVC용 Rust와 Windows SDK가 필요합니다. 소스 폴더에서 다음을 실행합니다.

```powershell
cargo run --release --locked -p sai
cargo run --release --locked -p sai-cli -- --size 1024 -o result.png
cargo test --release --workspace --locked
cargo clippy --release --workspace --all-targets --locked -- -D warnings
```

계산은 `core`, 데스크톱은 `desktop`, 명령줄은 `cli`에 있습니다. [연구 배경](README.md)과 [후속 실험](RESEARCH.md)도 참고하세요.
