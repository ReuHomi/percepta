# Percepta · 퍼셉타

[English](README.md) · **한국어**

**정지된 그림에 움직임의 방향을 그릴 수 있을까?** 퍼셉타는 사진이나 포스터를 색이 반복되는 곡선으로 바꾸는 Rust 연구 프로젝트입니다. 아래 그림은 모두 한 프레임의 PNG입니다. 동영상도, 재생 코드도 없습니다.

**0.2에서 추가된 착시 실험실:** 사진 없이 카페 벽과 팽창 타원을 그리거나, 두 사진을 합쳐 거리별로 다른 그림을 만들 수 있습니다. 데스크톱과 CLI 모두에서 편집하고 저장할 수 있습니다.

[실행 방법](#바로-실행하기) · [사용 안내(영문)](GUIDE.md) · [수식과 구현](#그림을-만드는-세-가지-규칙) · [연구 노트(영문)](RESEARCH.md) · [원 논문](https://doi.org/10.1145/1360612.1360661)

> [!CAUTION]
> 반복 무늬는 눈의 피로나 어지러움을 유발할 수 있습니다. 불편하면 즉시 보기를 멈추세요. 착시의 유무와 방향은 사람과 표시 조건에 따라 달라집니다.

## 01 · 같은 선, 다른 방향

[![서로 반대 방향으로 무늬를 배열한 열두 개의 동심원](figures/manual.png)](figures/manual.png)

**수동 벡터장.** 이웃한 원의 곡선을 반대 방향으로 따라가며 네 색을 배치했습니다. 한 점을 응시하기보다 원과 원 사이로 시선을 옮겨 보세요. 논문은 화면 너비의 절반 정도를 관찰 거리의 출발점으로 제안합니다. 그림이 작으면 클릭해 원래 크기로 열 수 있습니다.

## 02 · 한 장의 포스터, 두 가지 색 순서

| 입력 · 해 질 녘 | 비대칭 무늬 | 대칭 비교 |
|:---:|:---:|:---:|
| [![단순한 색면으로 그린 해와 능선](figures/source.png)](figures/source.png) | [![영역 경계를 따라 흐르는 색의 띠](figures/poster.png)](figures/poster.png) | [![같은 경로에서 색 배열을 대칭으로 바꾼 버전](figures/symmetric.png)](figures/symmetric.png) |

가운데와 오른쪽은 [같은 프로젝트](poster.json)에서 만들었습니다. 영역, 경로, 팔레트와 조각 길이는 같습니다. 가운데는 각 조각을 **A : B = 1 : 2**로 나누고, 오른쪽은 **A : B : A = 1 : 4 : 1**로 나눕니다. 두 색이 차지하는 길이는 그대로지만 조각의 좌우 비대칭이 사라집니다. 경계 개수도 달라지므로 완벽히 통제된 지각 실험은 아닙니다.

## 바로 실행하기

Rust 1.95 이상과 Cargo가 필요합니다. Windows의 MSVC 도구 모음과 Windows SDK가 설치된 환경에서 빌드했습니다. 아래 명령은 저장소 루트 기준입니다.

```sh
git clone https://github.com/ReuHomi/percepta.git
cd percepta
cargo run --release --locked -p percepta
```

한국어 데스크톱 앱에서 그림을 열거나 끌어 놓으세요. **경계를 따라 / 경계를 가로질러 / 모양의 긴 축을 따라** 중 하나를 선택하고, 영역을 클릭해 방향을 바꿉니다. `F11`은 그림 전용 보기입니다. [자세한 조작법과 마스크 규칙](GUIDE.md)

창 없이 실험하려면 다음 명령 중 하나를 실행하세요. 결과 파일이 이미 있으면 교체됩니다.

```sh
# 내장 포스터와 대칭 비교군
cargo run --release --locked -p percepta-cli -- poster.json -o result.png
cargo run --release --locked -p percepta-cli -- poster.json --symmetric -o control.png

# 사용자 입력과 프로젝트 저장
cargo run --release --locked -p percepta-cli -- photo.jpg --flow along --size 4096 --save-project project.json -o art.png

# 문서의 PNG 11장을 별도 폴더에 다시 생성
cargo run --release --locked -p percepta-core --example gallery -- target/gallery
```

입력은 양 변 각각 256~4096픽셀인 PNG·JPEG, 출력은 긴 변 최대 8192픽셀인 sRGB PNG입니다. 계산은 로컬에서 수행합니다. 프로젝트 JSON에는 원본과 마스크의 **경로**가 저장되므로 공개 전 확인하세요.

## 그림을 만드는 세 가지 규칙

기반 논문은 Ming-Te Chi, Tong-Yee Lee, Yingge Qu, Tien-Tsin Wong의 **[Self-Animating Images: Illusory Motion Using Repeated Asymmetric Patterns](https://doi.org/10.1145/1360612.1360661)**, *ACM Transactions on Graphics*, 27(3), 2008입니다. 퍼셉타는 저자들의 공식 코드가 아니라 **TYPE IIa 유선 기법을 독립적으로 구현한 프로젝트**입니다. 아래 식 번호는 원 논문을 따릅니다.

### 1. 곡선을 따라 색의 순서를 유지한다 — §4.1, 식 (1)

반복 비대칭 패턴(RAP)의 명도 순서는 검정(B), 어두운 회색(DG), 흰색(W), 밝은 회색(LG)입니다. 길이 비는 1:2:1:2입니다. 경로를 따라 잰 거리 $s$와 기준 주기 $S$에 대해 두 조각의 길이가 같다면 다음과 같습니다.

$$
P=(B,DG,DG,W,LG,LG),\qquad C(s)=P_{\left\lfloor 6(s\bmod S)/S\right\rfloor}
$$

인덱스는 0부터 시작합니다. $S=60$픽셀이면 각 색은 10, 20, 10, 20픽셀을 차지합니다. 실제 최적화에서는 어두운 조각과 밝은 조각의 길이를 독립적으로 바꾸므로 한 쌍의 길이가 항상 $S$인 것은 아닙니다.

**색을 넣는 법 — §5.** 구간 평균색을 D65 CIELAB로 바꿉니다. 기준 명도 $L=(0,25,100,75)$ 중 입력 명도 $L_0^{\ast}$와 가장 가까운 위치 $k$에 원래 색을 둡니다. 나머지 색은 기준 명도를 유지하고 일부 색의 $(a^{\ast},b^{\ast})$ 방향을 기본 180° 회전한 뒤 sRGB 색역 경계까지 채도를 조절합니다. 예를 들어 입력 RGB `(30,60,160)`의 결과는 다음과 같습니다.

![같은 팔레트의 비대칭 및 대칭 배치를 길이 비율대로 그린 도해](figures/rap.svg)

색은 [color.rs](core/src/color.rs), 폭과 구간별 그리기는 [draw.rs](core/src/draw.rs)에서 확인할 수 있습니다.

### 2. 이웃한 띠의 명도 차를 키운다 — §4.2, 식 (2)

나란한 띠에서 같은 색들이 맞물리면 넓은 덩어리로 합쳐져 보일 수 있습니다. 조각 $x$와 다른 유선 위 이웃 $y$ 사이의 명도 차를 크게 만드는 것이 배치 목표입니다.

$$
E_{\mathrm{fragment}}=\sum_{x\in X}\sum_{y\in N(x)}\bigl(L(x)-L(y)\bigr)^2
$$

퍼셉타는 실제 조각 전체 대신 **유선 위 표본**을 비교합니다. 가장 긴 선에서 시작해 완료된 선과 접촉이 긴 순으로 진행합니다. 밝게 시작하는 경우와 어둡게 시작하는 경우를 모두 시험하고, 각 길이는 $0.40S$부터 $0.65S$까지 $0.05S$ 간격으로 탐색합니다. 전체 표본 에너지가 초기 배치보다 작아지면 초기값으로 되돌립니다. [구현과 회귀 시험](core/src/fragments.rs)

### 3. 경계를 공유하는 영역의 흐름을 대비시킨다 — §6, 식 (3)·(4)

‘모양의 긴 축을 따라’ 모드에서는 영역 $i$의 단위 주축을 $d_i$, 방향 부호를 $c_i\in\{-1,+1\}$, 두 영역의 공유 경계 길이를 $w_{ij}$로 둡니다. 다음 값을 크게 만드는 부호를 찾습니다.

$$
E_{\mathrm{graph}}=\sum_{i\in R}\sum_{j\in N(i)}w_{ij}\arccos\bigl((c_i d_i)\cdot(c_j d_j)\bigr)
$$

긴 경계를 공유할수록 방향 선택에 더 큰 영향을 줍니다. 모든 부호를 함께 바꿔도 값이 같으므로 16영역 이하는 한 부호를 고정하고 나머지를 전수 탐색합니다. 그보다 많으면 20개 시작점에서 지역 탐색을 합니다. **이 식은 경계 평행·수직 모드에 적용하는 식이 아닙니다.** [영역과 벡터장](core/src/regions.rs)

두 에너지는 그림을 배열하는 기준입니다. 사람이 느끼는 속도나 착시의 세기로 해석할 수 없습니다.

## 논문과 다른 부분

| 단계 | 논문 | 퍼셉타 |
|---|---|---|
| 영역 분할 | 특정 분할 알고리즘을 지정하지 않음 | Lab 양방향 필터, 고정 시드 k-means++, 연결 영역 병합 또는 사용자 마스크 |
| 경계 흐름 | 영역별 [Gradient Vector Flow](https://doi.org/10.1109/CVPR.1997.609299) | 평활화한 유클리드 거리장의 기울기. 평행 모드는 화면 기준 시계 방향으로 90° 회전 |
| 유선 배치 | [Mebarki 외의 최원점 배치](https://doi.org/10.1109/VISUAL.2005.1532832) | 격자 거리 갱신으로 근사하고 양방향 RK4 적분. 짧은 선을 버리므로 회색 빈틈이 남을 수 있음 |
| 조각 최적화 | 임의의 선과 가까운 이웃, 겹침 안내 영상 | 가장 긴 선 우선, 폭의 1.5배 반경 안에서 이웃 선별 최근접 표본 비교 |
| 모양 방향 | 영역의 골격 방향 | 영역 픽셀 좌표의 주성분 축. 휘어진 골격을 직접 추출하지 않음 |

분석 격자는 긴 변 최대 1024픽셀입니다. 큰 출력에서는 곡선을 다시 그리지만 분석 때 사라진 세부가 복원되지는 않습니다. 처음에는 큰 색면과 단순한 윤곽의 포스터를 권합니다.

## 검증과 다음 실험

```sh
cargo test --release --workspace --all-targets --locked
cargo clippy --release --workspace --all-targets --locked -- -D warnings
```

색상 기준값, 직선의 색 길이, 이웃 영역의 반대 방향, 조각 에너지, 같은 환경에서의 PNG 바이트 재현성, 마스크와 반전, 메모리상 GUI 프레임을 검사합니다. 네이티브 창의 전체 조작과 통제된 관찰자 실험은 별도 검증이 필요합니다.

| 평행선이 기울어 보이는가? | 검은 중심이 넓어 보이는가? | 거리를 바꾸면 무엇이 남는가? |
|:---:|:---:|:---:|
| [![카페 벽](figures/wall.png)](figures/wall.png) | [![팽창 타원](figures/hole.png)](figures/hole.png) | [![초승달과 나비](figures/hybrid.png)](figures/hybrid.png) |

오른쪽 **착시 실험실**에서 모드를 선택하세요. 카페 벽은 수평 기준선을 켜서 확인하고, 팽창 타원은 선명한 경계와 비교할 수 있습니다. 하이브리드는 **원경 열기**에 멀리서 보일 큰 형태를, **근경 열기**에 가까이서 보일 세부선을 넣고 전체·1/4·1/12로 확인하세요. 화면의 축소와 기준선은 PNG에 포함되지 않지만, 비교 조건은 선택한 상태로 저장됩니다. **[비교 그림과 수식, 참고 논문 보기 →](RESEARCH.md)**

```sh
cargo run --release --locked -p percepta-cli -- --experiment wall --offset 0.5 -o wall.png
cargo run --release --locked -p percepta-cli -- --experiment hole --softness 1.14 -o hole.png
cargo run --release --locked -p percepta-cli -- --experiment hybrid --save-project hybrid.json -o hybrid.png
```

모든 그림은 이 저장소에서 직접 구성한 것입니다. 원 논문의 그림, PDF 및 제3자 사진은 배포하지 않습니다.
