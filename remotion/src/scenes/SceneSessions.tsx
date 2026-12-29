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

const SESSIONS = [
  { label: 'VODKA  v0.9.2', value: '90.0 FPS', counter: '42m' },
  { label: 'VODKA  v0.9.2', value: '88.4 FPS', counter: '28m' },
  { label: 'VODKA  v0.9.2', value: '87.1 FPS', counter: '1h 14m' },
  { label: 'VODKA  v0.9.1', value: '84.6 FPS', counter: '35m' },
  { label: 'VODKA  v0.9.1', value: '82.0 FPS', counter: '19m' },
  { label: 'VODKA  v0.9.0', value: '79.3 FPS', counter: '51m' },
];

const FPS_POINTS = [78, 84, 89, 86, 90, 90, 88, 90, 90, 89, 90, 87, 90, 90, 90];
const LOW1_POINTS = [62, 69, 75, 71, 79, 78, 74, 81, 78, 76, 80, 72, 79, 81, 78];
const CPU_POINTS = [48, 56, 61, 58, 63, 59, 64, 57, 62, 58, 55, 60, 58, 57, 56];
const RAM_POINTS = [64, 67, 70, 71, 72, 72, 73, 72, 73, 73, 74, 73, 74, 73, 73];

function toPolyline(vals: number[], w: number, h: number, maxVal: number): string {
  return vals
    .map((v, i) => {
      const x = (i / (vals.length - 1)) * w;
      const norm = Math.max(0, Math.min(1, v / maxVal));
      const y = h - 8 - norm * (h - 16);
      return `${x.toFixed(1)},${y.toFixed(1)}`;
    })
    .join(' ');
}

export const SceneSessions: React.FC = () => {
  const frame = useCurrentFrame();

  const enterOpacity = interpolate(frame, [0, 14], [0, 1], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.out(Easing.cubic),
  });
  const exitOpacity = interpolate(frame, [238, 252], [1, 0], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.in(Easing.cubic),
  });
  const slideX = interpolate(frame, [0, 22], [24, 0], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.out(Easing.exp),
  });

  // Live drawing stroke progress for the SVG telemetry graphs
  const drawProg = interpolate(frame, [16, 126], [0, 1], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.out(Easing.cubic),
  });

  const barProg = interpolate(frame, [40, 118], [0, 1], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.out(Easing.exp),
  });

  const metricProg = interpolate(frame, [10, 74], [0, 1], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.out(Easing.cubic),
  });

  const bgScale = interpolate(frame, [0, 252], [1.03, 1.07], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
  });

  const bands = [
    { label: '85–90', pct: 76 },
    { label: '75–85', pct: 18 },
    { label: '60–75', pct: 5 },
    { label: '< 60', pct: 1 },
  ];

  const chartW = 860;
  const fpsH = 165;
  const sysH = 115;

  return (
    <AbsoluteFill
      style={{
        backgroundColor: COLORS.vicePlumDeep,
        opacity: enterOpacity * exitOpacity,
      }}
    >
      <Img
        src={staticFile('wallpapers/wall_03_blur.jpg')}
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

      <TopNav title="SESSIONS" activeTab="SESSIONS" />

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
        {/* Left session history list */}
        <div
          style={{
            width: 620,
            flexShrink: 0,
            display: 'flex',
            flexDirection: 'column',
            justifyContent: 'space-between',
          }}
        >
          <div>
            {SESSIONS.map((s, i) => (
              <GtaRow
                key={`${s.label}-${i}`}
                label={s.label}
                value={s.value}
                counter={s.counter}
                selected={i === 0}
              />
            ))}
          </div>
          <GtaCounter current={1} total={21} />
        </div>

        {/* Right telemetry curves */}
        <div
          style={{
            flex: 1,
            maxWidth: 880,
            paddingTop: 12,
            display: 'flex',
            flexDirection: 'column',
            gap: 26,
          }}
        >
          <GtaDetailHeader title="VODKA  ·  SESSION TELEMETRY" />

          <div style={{ display: 'flex', gap: 46 }}>
            <GtaMetric
              value={(90.0 * metricProg).toFixed(1)}
              label="AVG FPS"
              accent={COLORS.accentCyan}
            />
            <GtaMetric
              value={(89.4 * metricProg).toFixed(1)}
              label="MEDIAN"
            />
            <GtaMetric
              value={`${Math.round(78 * metricProg)}`}
              label="1% LOW"
              accent={COLORS.accentCoral}
            />
            <GtaMetric
              value={`${(6.1 * metricProg).toFixed(1)}G`}
              label="PEAK VRAM"
            />
          </div>

          {/* Frame rate chart */}
          <div
            style={{
              paddingTop: 14,
              borderTop: `1px solid ${COLORS.hairline}`,
              display: 'flex',
              flexDirection: 'column',
              gap: 10,
            }}
          >
            <div
              style={{
                fontFamily: FONTS.body,
                fontSize: 18,
                color: COLORS.inkSoft,
              }}
            >
              Frame rate &nbsp;(
              <span style={{ color: COLORS.accentCyan }}>cyan avg</span>
              {' · '}
              <span style={{ color: COLORS.accentCoral }}>coral 1% low</span>)
            </div>
            <svg width={chartW} height={fpsH} viewBox={`0 0 ${chartW} ${fpsH}`}>
              <defs>
                <clipPath id="fpsReveal">
                  <rect x="0" y="0" width={chartW * drawProg} height={fpsH} />
                </clipPath>
              </defs>
              <line x1="0" y1={fpsH / 3} x2={chartW} y2={fpsH / 3} stroke="rgba(255,255,255,0.16)" strokeWidth="1" />
              <line x1="0" y1={(fpsH * 2) / 3} x2={chartW} y2={(fpsH * 2) / 3} stroke="rgba(255,255,255,0.16)" strokeWidth="1" />
              <g clipPath="url(#fpsReveal)">
                <polyline
                  points={toPolyline(LOW1_POINTS, chartW, fpsH, 100)}
                  fill="none"
                  stroke={COLORS.accentCoral}
                  strokeWidth="2.5"
                />
                <polyline
                  points={toPolyline(FPS_POINTS, chartW, fpsH, 100)}
                  fill="none"
                  stroke={COLORS.accentCyan}
                  strokeWidth="3.2"
                />
              </g>
            </svg>
          </div>

          {/* System load chart */}
          <div
            style={{
              paddingTop: 14,
              borderTop: `1px solid ${COLORS.hairline}`,
              display: 'flex',
              flexDirection: 'column',
              gap: 10,
            }}
          >
            <div
              style={{
                fontFamily: FONTS.body,
                fontSize: 18,
                color: COLORS.inkSoft,
              }}
            >
              System load &nbsp;(
              <span style={{ color: COLORS.warnAmber }}>amber CPU %</span>
              {' · '}
              <span style={{ color: COLORS.okMint }}>mint RAM %</span>)
            </div>
            <svg width={chartW} height={sysH} viewBox={`0 0 ${chartW} ${sysH}`}>
              <defs>
                <clipPath id="sysReveal">
                  <rect x="0" y="0" width={chartW * drawProg} height={sysH} />
                </clipPath>
              </defs>
              <line x1="0" y1={sysH / 2} x2={chartW} y2={sysH / 2} stroke="rgba(255,255,255,0.16)" strokeWidth="1" />
              <g clipPath="url(#sysReveal)">
                <polyline
                  points={toPolyline(CPU_POINTS, chartW, sysH, 100)}
                  fill="none"
                  stroke={COLORS.warnAmber}
                  strokeWidth="2.6"
                />
                <polyline
                  points={toPolyline(RAM_POINTS, chartW, sysH, 100)}
                  fill="none"
                  stroke={COLORS.okMint}
                  strokeWidth="2.6"
                />
              </g>
            </svg>
          </div>

          {/* 0px frame-time band bars */}
          <div
            style={{
              paddingTop: 12,
              borderTop: `1px solid ${COLORS.hairline}`,
              display: 'flex',
              flexDirection: 'column',
              gap: 10,
            }}
          >
            {bands.map((b) => (
              <div
                key={b.label}
                style={{
                  display: 'flex',
                  alignItems: 'center',
                  gap: 18,
                }}
              >
                <span
                  style={{
                    width: 78,
                    fontFamily: FONTS.mono,
                    fontSize: 16,
                    color: COLORS.inkSoft,
                  }}
                >
                  {b.label}
                </span>
                <div
                  style={{
                    flex: 1,
                    height: 9,
                    backgroundColor: COLORS.hairline,
                  }}
                >
                  <div
                    style={{
                      width: `${b.pct * barProg}%`,
                      height: '100%',
                      backgroundColor: COLORS.inkWhite,
                    }}
                  />
                </div>
                <span
                  style={{
                    width: 56,
                    textAlign: 'right',
                    fontFamily: FONTS.mono,
                    fontSize: 16,
                    color: COLORS.inkMuted,
                  }}
                >
                  {Math.round(b.pct * barProg)}%
                </span>
              </div>
            ))}
          </div>
        </div>
      </div>

      <BottomBar
        status="21 recorded sessions"
        prompts={[
          { label: 'REFRESH', keyLabel: 'R' },
          { label: 'BACK', keyLabel: 'ESC' },
        ]}
      />
    </AbsoluteFill>
  );
};
