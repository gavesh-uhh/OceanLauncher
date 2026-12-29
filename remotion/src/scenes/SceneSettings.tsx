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
  GtaCounter,
  GtaDetailHeader,
  GtaMetric,
  GtaRow,
  TopNav,
} from '../components/LauncherChrome';
import { COLORS, FONTS } from '../theme';

const ITEMS = [
  { label: 'Game Folder', value: 'GTA6.Xbox.v1.0.2.1' },
  { label: 'Wallpaper', value: 'Artwork 4', counter: '4 / 6', arrows: true },
  { label: 'Live Console on Launch', toggle: 1 },
  { label: 'Record Session Reports', toggle: 1 },
  { label: 'Auto-Backup Before Launch', toggle: 0 }, // animated Off -> On!
  { label: 'Auto-Backup After Exit', toggle: 0 },
  { label: 'Check Updates on Start', toggle: 1 },
  { label: 'Reduce Motion', toggle: 0 },
  { label: 'Toolchain & Runtimes', value: '4 / 4 OK' },
];

export const SceneSettings: React.FC = () => {
  const frame = useCurrentFrame();

  const enterOpacity = interpolate(frame, [0, 14], [0, 1], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.out(Easing.cubic),
  });
  const exitOpacity = interpolate(frame, [202, 216], [1, 0], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.in(Easing.cubic),
  });
  const slideX = interpolate(frame, [0, 22], [24, 0], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.out(Easing.exp),
  });

  // Step selection bar from row 3 -> row 4 ("Auto-Backup Before Launch")
  const stepMix = interpolate(frame, [38, 54], [0, 1], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.out(Easing.cubic),
  });
  // Flip GTA VI pill toggle Off -> On at frame 90 (14.5s global)
  const toggleFlip = interpolate(frame, [88, 106], [0, 1], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.inOut(Easing.cubic),
  });

  const bgScale = interpolate(frame, [0, 216], [1.02, 1.06], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
  });

  const onRow4 = stepMix >= 0.5;

  return (
    <AbsoluteFill
      style={{
        backgroundColor: COLORS.vicePlumDeep,
        opacity: enterOpacity * exitOpacity,
      }}
    >
      <Img
        src={staticFile('wallpapers/wall_04_blur.jpg')}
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

      <TopNav title="SETTINGS" activeTab="SETTINGS" />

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
        <div
          style={{
            width: 680,
            flexShrink: 0,
            display: 'flex',
            flexDirection: 'column',
            justifyContent: 'space-between',
          }}
        >
          <div>
            {ITEMS.map((item, idx) => {
              const highlightOpacity =
                idx === 3 ? 1 - stepMix : idx === 4 ? stepMix : 0;
              const toggleVal =
                idx === 4 ? toggleFlip : item.toggle;
              return (
                <GtaRow
                  key={item.label}
                  label={item.label}
                  value={item.value}
                  counter={item.counter}
                  hasArrows={item.arrows}
                  toggleProgress={toggleVal}
                  highlightOpacity={highlightOpacity}
                />
              );
            })}
          </div>
          <GtaCounter current={onRow4 ? 5 : 4} total={ITEMS.length} />
        </div>

        <div
          style={{
            flex: 1,
            maxWidth: 820,
            paddingTop: 12,
            display: 'flex',
            flexDirection: 'column',
            gap: 28,
          }}
        >
          <GtaDetailHeader
            title={
              onRow4
                ? 'AUTO-BACKUP BEFORE LAUNCH'
                : 'RECORD SESSION REPORTS'
            }
          />
          <div
            style={{
              fontFamily: FONTS.body,
              fontSize: 22,
              lineHeight: 1.5,
              color: COLORS.inkSoft,
            }}
          >
            {onRow4
              ? 'Creates a verified snapshot of your active save directory before launching the game — zero risk, instant restore.'
              : 'Captures frame pacing, 1% lows, CPU, RAM and VRAM telemetry after every play session inside the Sessions tab.'}
          </div>

          <div
            style={{
              marginTop: 22,
              paddingTop: 26,
              borderTop: `1px solid ${COLORS.hairline}`,
              display: 'flex',
              flexDirection: 'column',
              gap: 18,
            }}
          >
            <div
              style={{
                fontFamily: FONTS.mono,
                fontSize: 16,
                letterSpacing: '0.16em',
                color: COLORS.inkMuted,
              }}
            >
              CLEAN-ROOM ARCHITECTURE
            </div>
            <div style={{ display: 'flex', gap: 52 }}>
              <GtaMetric value="RUST + GPUI" label="NATIVE ENGINE" />
              <GtaMetric value="62 MS" label="COLD START" accent={COLORS.accentCyan} />
              <GtaMetric value="95 MB" label="IDLE RAM" />
            </div>
          </div>
        </div>
      </div>

      <BottomBar
        status={
          toggleFlip > 0.6
            ? 'Auto-backup enabled'
            : ''
        }
        prompts={[
          { label: 'CHECK TOOLS', keyLabel: 'R' },
          { label: 'BACK', keyLabel: 'ESC' },
        ]}
      />
    </AbsoluteFill>
  );
};
