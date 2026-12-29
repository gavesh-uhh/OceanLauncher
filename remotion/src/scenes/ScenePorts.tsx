import React from 'react';
import {
  AbsoluteFill,
  Easing,
  Img,
  interpolate,
  staticFile,
  useCurrentFrame,
} from 'remotion';
import {
  BottomBar,
  GtaActionButton,
  GtaCounter,
  GtaDetailHeader,
  GtaMetric,
  GtaRow,
  TopNav,
} from '../components/LauncherChrome';
import { COLORS, FONTS } from '../theme';

const PORT_ROWS = [
  { label: 'Filter', value: 'All', counter: '1 / 3', arrows: true },
  { label: 'Sort', value: 'Best Fit', counter: '1 / 3', arrows: true },
  { label: 'Search', value: 'Type to filter' },
  { label: 'clancy-larp', value: '85 FIT' },
  { label: 'Darner', value: '89 FIT' },
  { label: 'larp-more-better', value: '89 FIT' },
  { label: 'victory-bogdy', value: '92 FIT' },
  { label: 'VODKA', value: 'v0.9.2' },
  { label: 'ReVive', value: '64 FIT' },
];

export const ScenePorts: React.FC = () => {
  const frame = useCurrentFrame();

  const enterOpacity = interpolate(frame, [0, 14], [0, 1], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.out(Easing.cubic),
  });
  const exitOpacity = interpolate(frame, [262, 276], [1, 0], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.in(Easing.cubic),
  });
  const slideX = interpolate(frame, [0, 22], [24, 0], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.out(Easing.exp),
  });

  // White selection bar smoothly steps from victory-bogdy (idx 6) down to VODKA (idx 7) at frame 96 (5.8s global)
  const stepMix = interpolate(frame, [92, 108], [0, 1], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.out(Easing.cubic),
  });
  const isVodka = stepMix >= 0.5;

  // Animated tabular counters on right detail column
  const countProgress = interpolate(frame, [104, 152], [0, 1], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.out(Easing.cubic),
  });
  const rigFit = isVodka ? Math.round(92 + 2 * countProgress) : 92;
  const pct = isVodka ? Math.round(95 + countProgress) : 95;
  const stab = isVodka ? Math.round(98 * countProgress) : 0;

  const detailFade = interpolate(frame, [102, 122], [0, 1], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.out(Easing.cubic),
  });

  const bgScale = interpolate(frame, [0, 276], [1.02, 1.06], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
  });

  return (
    <AbsoluteFill
      style={{
        backgroundColor: COLORS.vicePlumDeep,
        opacity: enterOpacity * exitOpacity,
      }}
    >
      {/* Real Gaussian-blurred Vice-plum menu backdrop */}
      <Img
        src={staticFile('wallpapers/wall_02_blur.jpg')}
        style={{
          position: 'absolute',
          inset: 0,
          width: '100%',
          height: '100%',
          objectFit: 'cover',
          transform: `scale(${bgScale})`,
        }}
      />
      <div
        style={{
          position: 'absolute',
          inset: 0,
          backgroundColor: COLORS.menuVeil,
        }}
      />

      <TopNav title="PORTS" activeTab="PORTS" />

      {/* Bounded two-column GTA VI scroll menu matching real OceanLauncher max-width layout */}
      <div
        style={{
          position: 'absolute',
          top: 156,
          bottom: 84,
          left: 72,
          right: 72,
          maxWidth: 1680,
          display: 'flex',
          gap: 80,
          transform: `translateX(${slideX}px)`,
        }}
      >
        {/* Left hairline-divided scroll list */}
        <div
          style={{
            width: 660,
            flexShrink: 0,
            display: 'flex',
            flexDirection: 'column',
            justifyContent: 'space-between',
          }}
        >
          <div>
            {PORT_ROWS.map((row, idx) => {
              const highlightOpacity =
                idx === 6 ? 1 - stepMix : idx === 7 ? stepMix : 0;
              return (
                <GtaRow
                  key={row.label}
                  label={row.label}
                  value={row.value}
                  counter={row.counter}
                  hasArrows={row.arrows}
                  highlightOpacity={highlightOpacity}
                />
              );
            })}
          </div>
          <GtaCounter current={isVodka ? 8 : 7} total={11} />
        </div>

        {/* Right open floating detail column (zero card boxes) */}
        <div
          style={{
            flex: 1,
            maxWidth: 860,
            paddingTop: 12,
            display: 'flex',
            flexDirection: 'column',
            gap: 28,
            opacity: isVodka ? detailFade : 1,
          }}
        >
          <GtaDetailHeader
            title={isVodka ? 'VODKA  ·  V0.9.2' : 'VICTORY-BOGDY'}
          />
          <div
            style={{
              fontFamily: FONTS.body,
              fontSize: 21,
              lineHeight: 1.5,
              color: COLORS.inkSoft,
            }}
          >
            {isVodka
              ? 'Installed locally with DirectStorage streaming, tear-free frame pacing, RCAS sharpening, and instant one-click launch from OceanLauncher.'
              : 'High-compatibility build targeting desktop & laptop RTX GPUs with active community tuning.'}
          </div>

          <div style={{ display: 'flex', gap: 52, padding: '6px 0' }}>
            <GtaMetric value={`${rigFit}`} label="RIG FIT" />
            <GtaMetric value={`${pct}%`} label="PROGRESS" />
            <GtaMetric
              value={`${stab}%`}
              label="STABILITY"
              accent={isVodka ? COLORS.okMint : COLORS.inkWhite}
            />
            <GtaMetric value={isVodka ? '8G' : '12G'} label="VRAM TARGET" />
          </div>

          <div style={{ display: 'flex', flexWrap: 'wrap', gap: 12 }}>
            <GtaActionButton
              label={isVodka ? 'LAUNCH' : 'INSTALL'}
              primary
            />
            {isVodka && (
              <>
                <GtaActionButton label="OPTIONS" />
                <GtaActionButton label="PREP SHADERS" />
                <GtaActionButton label="REPAIR LINKS" />
                <GtaActionButton label="FOLDER" />
              </>
            )}
          </div>

          <div
            style={{
              paddingTop: 8,
              display: 'flex',
              flexDirection: 'column',
              gap: 10,
              fontFamily: FONTS.body,
              fontSize: 19,
              color: COLORS.inkSoft,
            }}
          >
            {[
              '+  Zero-copy hardlink workspace keeps game files untouched',
              '+  Pre-decoded 1080p artwork & 62 ms cold startup',
              '+  Native frame pacing & per-port launch flag editor',
            ].map((line, i) => {
              const rowFade = interpolate(
                frame,
                [122 + i * 10, 144 + i * 10],
                [0, 1],
                { extrapolateLeft: 'clamp', extrapolateRight: 'clamp' },
              );
              return (
                <div
                  key={line}
                  style={{
                    opacity: isVodka ? rowFade : 0.4,
                    transform: `translateY(${(1 - (isVodka ? rowFade : 1)) * 10}px)`,
                  }}
                >
                  {line}
                </div>
              );
            })}
          </div>
        </div>
      </div>

      <BottomBar
        status="11 ports loaded  ·  VODKA v0.9.2 ready"
        prompts={[
          { label: 'REFRESH', keyLabel: 'R' },
          { label: 'BACK', keyLabel: 'ESC' },
        ]}
      />
    </AbsoluteFill>
  );
};
