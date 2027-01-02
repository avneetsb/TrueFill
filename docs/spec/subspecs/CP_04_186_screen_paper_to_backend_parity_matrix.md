# CP_04 — 187-Screen Paper-to-Backend Parity Matrix (`00`–`19`)

## 1. Six-Tier Hierarchical Page Architecture (20 Pages, 17 Operator Views, 187 Screens)
All UI screens follow strict plain-English naming (`ADR-UI-04`, zero `C01..C27` or `(View <n>)` strings) and zero manual trade buttons (`ARCH-14`):

| Page | Hierarchical Section | Screens | Route / Chord | Primary Backend Surface |
|---|---|---|---|---|
| `00` | Design System & Components (incl. `00.5` Okabe-Ito Colorblind & 17-View System) | 5 | Design tokens | `ui_operator_preferences` (`m0020`/`m0028`) |
| `01` | Login, Auth & Security (`01.1`–`01.9`: Desktop, Recovery/Passkey/API Keys, Mobile, Tablet) | 9 | `/login`, `/setup`, `/locked`, `/security` (`g k`) | `/api/v1/auth/*`, `/ws/v1/auth/session-events` |
| `02` | Home (`02.1`–`02.11`: Live, Paper, Pre-Market, Top-20, Halted, Holiday, Mobile, Tablet) | 11 | `/` (`g h`) | `/api/v1/portfolio`, `/api/v1/risk/premarket-plan`, `/ws/v1/stream` |
| `03` | Option Chain (`03.1`–`03.10`: NIFTY Live, Expiry +2% ELM, MCX, Payoff, Mobile, Tablet) | 10 | `/option-chain` (`g c`) | `/api/v1/brokers/option-chain`, `/ws/v1/market-data` |
| `04` | Approvals & Alerts (`04.1`–`04.9`: Queue, Alerts, Audit, Webhook Drawer, Mobile, Tablet) | 9 | `/approvals` (`g a`) | `/api/v1/oms/approvals/*`, `/api/v1/webhooks/inbound-log` |
| `05` | Risk & Rules (`05.1`–`05.9`: Healthy, Pre-Market Funds, Contiguous Windows, Mobile, Tablet) | 9 | `/risk` (`g r`) | `/api/v1/policies/*`, `/api/v1/rules/*`, `/api/v1/rates/governor-audit` |
| `06` | Daily Tasks & Storage (`06.1`–`06.9`: DAG, 5-Yr Rules Ledger, Storage Tiering, Mobile, Tablet) | 9 | `/tasks` (`g d`) | `/api/v1/jobs/*`, `/api/v1/storage/tiering` |
| `07` | Strategy Discovery (`07.1`–`07.9`: Backtests, Top-20 Queue, 6-Pillar Matrix, Mobile, Tablet) | 9 | `/strategy-lab` (`g 6`) | `/api/v1/strategies/*`, `/api/v1/allocation/top20-queue` |
| `08` | Trade Journal (`08.1`–`08.17`: Daily/Weekly/Monthly/Yearly, Broker/Strategy/Symbol, RL) | 17 | `/journal` (`g 7`) | `/api/v1/journal/*`, `/api/v1/ledger/*` |
| `09` | AI & Market Mood (`09.1`–`09.9`: Mood, Regime, RL DR-OPE Gate, Budgets, Mobile, Tablet) | 9 | `/ml` (`g 8`) | `/api/v1/ml/*`, `/api/v1/regime/state`, `/api/v1/rl/*` |
| `10` | Live Promotions (`10.1`–`10.9`: Funnel, Active Board, Checklist/Demote, Mobile, Tablet) | 9 | `/promotions` (`g p`) | `/api/v1/governance/*`, `/api/v1/autofactory/*` |
| `11` | Tax & ITR (`11.1`–`11.9`: FY/CA Pack, Speculative vs F&O, AIS/TIS, CSV/Lock, Mobile, Tablet) | 9 | `/tax` (`g 0`) | `/api/v1/tax/*` (float-free `ARCH-09`) |
| `12` | Symbol Picker (`12.1`–`12.9`: Top Picks, Exclusions, 5-Yr History, Pin/Disk, Mobile, Tablet) | 9 | `/screener` (`g s`) | `/api/v1/screener/*` |
| `13` | Data Analytics & Readiness (`13.1`–`13.9`: Coverage, 4-Stage Readiness, 4-Lane WS, Mobile, Tablet) | 9 | `/analytics` (`g n`) | `/api/v1/analytics/*`, `/api/v1/ws/lanes` |
| `14` | This Machine & Backup (`14.1`–`14.10`: Single Host, Backup, 20 Drills, **14.10 Local AI Engine**) | 10 | `/machine` (`g m`) | `/api/v1/host/*`, `/api/v1/storage/*`, `/api/v1/system/compute/*`, `/api/v1/chaos/scorecards`, `/api/v1/system/ai-engine*` |
| `15` | Broker Hub (`15.1`–`15.10`: 3-Broker Cards, Wizard, OAuth/CAPTCHA, 8-Pt Probe, Mobile, Tablet) | 10 | `/brokers` (`g b`) | `/api/v1/brokers/*`, `/ws/v1/brokers/auth-events` |
| `16` | Secret Vault (`16.1`–`16.8`: Unlock, Recovery Kit, 5-Domain Inventory, Drift Repair, Mobile, Tablet) | 8 | `/vault` (`g v`) | `/api/v1/vault/*`, `/ws/v1/vault/status` |
| `17` | Logs & Monitor (`17.1`–`17.9`: Health, Live Log Stream, Tempo Waterfall, Auto-Trim, Mobile, Tablet) | 9 | `/monitor` (`g l`) | `/api/v1/monitor/*`, `/ws/v1/monitor/logs` |
| `18` | Safety Modals & Error States (`18.1`–`18.7`: Emergency Stop, `⌘K`, Re-Auth, Offline/Maintenance) | 7 | Global overlays | `/oob-kill/trip`, `/api/v1/search` |
| `19` | Mobile & Tablet App Shell (`19.1`–`19.10`: `390px` Mobile & `768px` Tablet 17-View Drawers) | 10 | Responsive shell | Responsive viewport adapters |
| **Total** | **20 Pages / 17 Views** | **187** | Full parity | 100% OpenAPI 3.1 + WS + `ARCH-15` covered |

## 2. References
- [UI Operator Command Center](../components/UI_operator_command_center.md)
- [Paper Design Book README](../../design/paper/README.md)
