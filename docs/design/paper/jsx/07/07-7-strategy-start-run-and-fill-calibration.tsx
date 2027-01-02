// Synced from Paper file 01MAYYT75FV1GRP7ZD07TTWTFZ artboard aORI (07.7 · Strategy — Start Run & Fill Calibration)
import SafetyHeader from 'paper:components/Ca6';
import SidebarNav from 'paper:components/Ca7';
import StatusBadge from 'paper:components/Ca1';
import ModalShell from 'paper:components/Ca9';
import FormInput from 'paper:components/CaC';
import SectionCard from 'paper:components/CaB';
import AppButton from 'paper:components/CaA';

export default function Screen07_7() {
  return (
<div id="aORI" layer-name={'07.7 · Strategy — Start Run & Fill Calibration'} style={{ backgroundColor: '#0A0B0D', boxSizing: 'border-box', display: 'flex', flexDirection: 'column', height: 'fit-content', overflow: 'clip', width: '1440px' }}>
  <div id="aOSA" layer-name={'Strategy Start Run & Fill Realism Calibration'} style={{ boxSizing: 'border-box', display: 'flex', flexDirection: 'column', width: '100%' }}>
    <SafetyHeader id="aORV" mode="live" device="desktop" />
    <div id="aOS9" style={{ boxSizing: 'border-box', display: 'flex', width: '100%' }}>
      <SidebarNav id="aORW" activeRoute="strategy-lab" />
      <div id="aOS8" style={{ backgroundColor: '#0A0B0D', boxSizing: 'border-box', display: 'flex', flexBasis: '0%', flexDirection: 'column', flexGrow: '1', flexShrink: '1', gap: '16px', paddingBlock: '20px', paddingInline: '24px' }}>
        <div id="aOS1" style={{ alignItems: 'center', boxSizing: 'border-box', display: 'flex', justifyContent: 'space-between' }}>
          <div id="aORZ" style={{ boxSizing: 'border-box', display: 'flex', flexDirection: 'column', gap: '3px' }}>
            <span id="aORX" style={{ boxSizing: 'border-box', color: '#F3F5F8', display: 'inline-block', fontFamily: '"Inter", system-ui', fontSize: '20px', fontWeight: 700 }}>
              Strategy Discovery — Start Discovery Run, Fill-Realism Calibration &amp; Send to Practice
            </span>
            <span id="aORY" style={{ boxSizing: 'border-box', color: '#A0A8B8', display: 'inline-block', fontFamily: '"Inter", system-ui', fontSize: '12px' }}>
              Launch bounded overnight discovery on M5 Max, approve weekly fill-realism slippage calibration, and graduate winners to Practice
            </span>
          </div>
          <StatusBadge id="aOS0" variant="ok" label="Zero Overfit Guard" />
        </div>
        <div id="aOS7" style={{ boxSizing: 'border-box', display: 'flex', gap: '16px' }}>
          <div id="aOS3" style={{ boxSizing: 'border-box', flexBasis: '0%', flexGrow: '1', flexShrink: '1' }}>
            <ModalShell id="aOS2" variant="default" title="Start Strategy Discovery Run" subtitle="Runs strictly offline on Lane 3 · Zero impact on live trading latency" badgeText="M5 Max · 128 GB" width={540}>
              {[<div key="aOSB" id="aOSB" style={{ boxSizing: 'border-box', display: 'flex', flexDirection: 'column', gap: '10px' }}>
                <FormInput id="aOSC" kind="text" label="Target Universe" value={'Top-20 Per Broker (Dhan F&O, Zerodha EQ, Fyers MCX)'} width={496} />
                <div id="aOSD" style={{ boxSizing: 'border-box', display: 'flex', gap: '10px' }}>
                  <FormInput id="aOSE" kind="text" label="Max Trials Budget" value="2,500 Candidates" width={240} />
                  <FormInput id="aOSF" kind="text" label="Stop Time Cutoff" value="08:15 IST (Hard Stop)" width={240} />
                </div>
                <span id="aOSG" style={{ boxSizing: 'border-box', color: '#A0A8B8', display: 'inline-block', fontFamily: '"Inter", system-ui', fontSize: '11px' }}>
                  Dead-end families already tested are automatically skipped via permanent permutation memory.
                </span>
              </div>]}
            </ModalShell>
          </div>
          <div id="aOS6" style={{ boxSizing: 'border-box', display: 'flex', flexBasis: '0%', flexDirection: 'column', flexGrow: '1', flexShrink: '1', gap: '12px' }}>
            <SectionCard id="aOS4" title="Weekly Fill-Realism Calibration Review" subtitle="Compares simulated L5 fills vs actual live broker fills over past 14 sessions" badgeLabel="Ready for Sign-Off" badgeVariant="warn">
              {[<div key="aOSK" id="aOSK" style={{ boxSizing: 'border-box', display: 'flex', flexDirection: 'column', gap: '8px' }}>
                <div id="aOSL" style={{ boxSizing: 'border-box', display: 'flex', justifyContent: 'space-between' }}>
                  <span id="aOSM" style={{ boxSizing: 'border-box', color: '#D5DCE6', display: 'inline-block', fontFamily: '"JetBrains Mono", system-ui', fontSize: '11px' }}>
                    Simulated Slippage: 1.8 bps
                  </span>
                  <span id="aOSN" style={{ boxSizing: 'border-box', color: '#D5DCE6', display: 'inline-block', fontFamily: '"JetBrains Mono", system-ui', fontSize: '11px' }}>
                    Realized Live: 2.3 bps (+0.5 bps)
                  </span>
                </div>
                <span id="aOSO" style={{ boxSizing: 'border-box', color: '#A0A8B8', display: 'inline-block', fontFamily: '"Inter", system-ui', fontSize: '11px' }}>
                  Proposed update tightens simulator fill penalty by +0.5 bps so future backtests stay conservative.
                </span>
                <div id="aOSP" style={{ boxSizing: 'border-box', display: 'flex', gap: '8px', justifyContent: 'end' }}>
                  <AppButton id="aOSQ" variant="ghost" size="sm" label="Keep Previous" />
                  <AppButton id="aOSR" variant="primary" size="sm" label="Approve Stricter Calibration" />
                </div>
              </div>]}
            </SectionCard>
            <SectionCard id="aOS5" title="Send Winner to Practice Tracking (Slot 7 / 10)" subtitle="NIFTY Opening-Range Iron Fly v4 · Min Capital ₹3.10L · Cushion 2.8×" badgeLabel="6/6 Pillars Pass" badgeVariant="ok">
              {[<div key="aOSS" id="aOSS" style={{ alignItems: 'center', boxSizing: 'border-box', display: 'flex', justifyContent: 'space-between' }}>
                <span id="aOST" style={{ boxSizing: 'border-box', color: '#D5DCE6', display: 'inline-block', fontFamily: '"Inter", system-ui', fontSize: '12px' }}>
                  Starts shadow tracking real live ticks with virtual money (0 real orders).
                </span>
                <AppButton id="aOSU" variant="primary" size="sm" label="Send to Practice" />
              </div>]}
            </SectionCard>
          </div>
        </div>
      </div>
    </div>
  </div>
</div>
  );
}
