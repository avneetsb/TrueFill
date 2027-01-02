// Synced from Paper file 01MAYYT75FV1GRP7ZD07TTWTFZ artboard aORK (07.9 · Strategy — Tablet Rule Tree & Queue)
import SafetyHeader from 'paper:components/Ca6';
import SidebarNav from 'paper:components/Ca7';
import AppButton from 'paper:components/CaA';
import SectionCard from 'paper:components/CaB';

export default function Screen07_9() {
  return (
<div id="aORK" layer-name={'07.9 · Strategy — Tablet Rule Tree & Queue'} style={{ backgroundColor: '#0A0B0D', boxSizing: 'border-box', display: 'flex', flexDirection: 'column', height: 'fit-content', overflow: 'clip', width: '768px' }}>
  <div id="aOU0" layer-name={'Strategy Tablet Rule Tree & Queue'} style={{ backgroundColor: '#0A0B0D', boxSizing: 'border-box', display: 'flex', flexDirection: 'column', width: '100%' }}>
    <SafetyHeader id="aOTO" mode="live" device="tablet" />
    <div id="aOTZ" style={{ boxSizing: 'border-box', display: 'flex', width: '100%' }}>
      <SidebarNav id="aOTP" activeRoute="strategy-lab" collapsed={true} showScrollbar={false} />
      <div id="aOTY" style={{ boxSizing: 'border-box', display: 'flex', flexBasis: '0%', flexDirection: 'column', flexGrow: '1', flexShrink: '1', gap: '12px', paddingBlock: '14px', paddingInline: '16px' }}>
        <div id="aOTS" style={{ alignItems: 'center', boxSizing: 'border-box', display: 'flex', justifyContent: 'space-between' }}>
          <span id="aOTQ" style={{ boxSizing: 'border-box', color: '#F3F5F8', display: 'inline-block', fontFamily: '"Inter", system-ui', fontSize: '18px', fontWeight: 700 }}>
            Strategy Discovery · Tablet
          </span>
          <AppButton id="aOTR" variant="primary" size="sm" label="Start Run" />
        </div>
        <div id="aOTX" style={{ boxSizing: 'border-box', display: 'flex', gap: '12px' }}>
          <div id="aOTU" style={{ boxSizing: 'border-box', flexBasis: '0%', flexGrow: '1', flexShrink: '1' }}>
            <SectionCard id="aOTT" title="Top-20 Conviction Winners" subtitle="Ranked by net expectancy after fees" badgeLabel="3 Ready" badgeVariant="ok">
              {[<div key="aOU1" id="aOU1" style={{ boxSizing: 'border-box', display: 'flex', flexDirection: 'column', gap: '8px' }}>
                <div id="aOU2" style={{ backgroundColor: '#151B28', border: '1px solid #3B82F6', borderRadius: '8px', boxSizing: 'border-box', padding: '9px' }}>
                  <div id="aOU3" style={{ boxSizing: 'border-box', color: '#F3F5F8', fontFamily: '"Inter", system-ui', fontSize: '16px', whiteSpaceCollapse: 'preserve' }}>
                    <span style={{ fontSize: '12px', fontWeight: 700, lineHeight: '16px' }}>#1 NIFTY Iron Fly v4 (Dhan)</span><br /><span style={{ color: '#6EE7B7', fontFamily: '"JetBrains Mono", system-ui', fontSize: '10px', lineHeight: '12px' }}>PF 2.14 · Stress OK · ₹3.10L Min</span>
                  </div>
                </div>
                <div id="aOU4" style={{ backgroundColor: '#15181E', borderRadius: '8px', boxSizing: 'border-box', padding: '9px' }}>
                  <div id="aOU5" style={{ boxSizing: 'border-box', color: '#F3F5F8', fontFamily: '"Inter", system-ui', fontSize: '16px', whiteSpaceCollapse: 'preserve' }}>
                    <span style={{ fontSize: '12px', fontWeight: 600, lineHeight: '16px' }}>#2 GOLDM Breakout v2 (Fyers)</span><br /><span style={{ color: '#A0A8B8', fontFamily: '"JetBrains Mono", system-ui', fontSize: '10px', lineHeight: '12px' }}>PF 1.92 · Stress OK · ₹2.40L Min</span>
                  </div>
                </div>
              </div>]}
            </SectionCard>
          </div>
          <div id="aOTW" style={{ boxSizing: 'border-box', flexBasis: '0%', flexGrow: '1', flexShrink: '1' }}>
            <SectionCard id="aOTV" title="Plain-English Rule Flow" subtitle="Zero black-box code" badgeLabel="6/6 Pillars" badgeVariant="info">
              {[<div key="aOU6" id="aOU6" style={{ boxSizing: 'border-box', display: 'flex', flexDirection: 'column', gap: '6px' }}>
                <div id="aOU7" style={{ backgroundColor: '#15181E', borderRadius: '6px', boxSizing: 'border-box', padding: '7px' }}>
                  <div id="aOU8" style={{ boxSizing: 'border-box', color: '#D5DCE6', fontFamily: '"Inter", system-ui', fontSize: '11px' }}>
                    1. Market Mood = Calm Range &amp; Post-CAS (09:20+)
                  </div>
                </div>
                <div id="aOU9" style={{ backgroundColor: '#15181E', borderRadius: '6px', boxSizing: 'border-box', padding: '7px' }}>
                  <div id="aOUA" style={{ boxSizing: 'border-box', color: '#D5DCE6', fontFamily: '"Inter", system-ui', fontSize: '11px' }}>
                    2. Enter ATM Straddle + 200-pt Protective Wings
                  </div>
                </div>
                <div id="aOUB" style={{ backgroundColor: '#15181E', borderRadius: '6px', boxSizing: 'border-box', padding: '7px' }}>
                  <div id="aOUC" style={{ boxSizing: 'border-box', color: '#D5DCE6', fontFamily: '"Inter", system-ui', fontSize: '11px' }}>
                    3. Hard Exit at 15:10 IST or 1× Initial Stop
                  </div>
                </div>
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
