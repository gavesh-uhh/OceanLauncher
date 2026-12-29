import React from 'react';
import {
  AbsoluteFill,
  Easing,
  Img,
  interpolate,
  staticFile,
  useCurrentFrame,
} from 'remotion';
import { COLORS, FONTS } from '../theme';

export const SceneFinale: React.FC = () => {
  const frame = useCurrentFrame();

  const enterOpacity = interpolate(frame, [0, 20], [0, 1], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.out(Easing.cubic),
  });
  const endFade = interpolate(frame, [172, 204], [1, 0], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.in(Easing.cubic),
  });

  const zoom = interpolate(frame, [0, 204], [1.0, 1.07], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
  });

  const oceanClip = interpolate(frame, [10, 38], [100, 0], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.out(Easing.exp),
  });
  const oceanY = interpolate(frame, [10, 40], [28, 0], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.out(Easing.exp),
  });
  const tagWipe = interpolate(frame, [22, 46], [100, 0], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.out(Easing.exp),
  });
  const flankLineW = interpolate(frame, [24, 62], [0, 220], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.out(Easing.exp),
  });
  const subOpacity = interpolate(frame, [38, 68], [0, 1], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
  });
  const bracketOpacity = interpolate(frame, [14, 42], [0, 0.72], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
  });

  const stroke = '1.5px solid rgba(255, 255, 255, 0.42)';

  return (
    <AbsoluteFill
      style={{
        backgroundColor: COLORS.obsidian,
        opacity: enterOpacity * endFade,
      }}
    >
      <Img
        src={staticFile('wallpapers/wall_04.jpg')}
        style={{
          width: '100%',
          height: '100%',
          objectFit: 'cover',
          transform: `scale(${zoom})`,
        }}
      />
      <Img
        src={staticFile('wallpapers/wall_04_play_blur.png')}
        style={{
          position: 'absolute',
          inset: 0,
          width: '100%',
          height: '100%',
          objectFit: 'cover',
        }}
      />
      {/* Richer centered plum-dark contrast scrim so typography pops effortlessly */}
      <div
        style={{
          position: 'absolute',
          inset: 0,
          background:
            'radial-gradient(ellipse 58% 44% at 50% 50%, rgba(12, 5, 18, 0.62) 0%, rgba(12, 5, 18, 0.24) 58%, rgba(5, 5, 8, 0.78) 100%)',
        }}
      />

      {/* Architectural 0px corner L-brackets */}
      <div style={{ position: 'absolute', top: 52, left: 52, width: 28, height: 28, borderTop: stroke, borderLeft: stroke, opacity: bracketOpacity }} />
      <div style={{ position: 'absolute', top: 52, right: 52, width: 28, height: 28, borderTop: stroke, borderRight: stroke, opacity: bracketOpacity }} />
      <div style={{ position: 'absolute', bottom: 52, left: 52, width: 28, height: 28, borderBottom: stroke, borderLeft: stroke, opacity: bracketOpacity }} />
      <div style={{ position: 'absolute', bottom: 52, right: 52, width: 28, height: 28, borderBottom: stroke, borderRight: stroke, opacity: bracketOpacity }} />

      {/* Centered signature OCEAN + solid white 0px LAUNCHER lockup */}
      <AbsoluteFill
        style={{
          display: 'flex',
          flexDirection: 'column',
          alignItems: 'center',
          justifyContent: 'center',
          gap: 18,
        }}
      >
        <div
          style={{
            clipPath: `inset(${oceanClip}% 0% 0% 0%)`,
            transform: `translateY(${oceanY}px)`,
            fontFamily: FONTS.display,
            fontSize: 132,
            fontWeight: 700,
            lineHeight: 0.92,
            letterSpacing: '0.16em',
            textIndent: '0.16em',
            background:
              'linear-gradient(180deg, #FFFFFF 0%, #F4ECFA 62%, #D4B7E2 100%)',
            WebkitBackgroundClip: 'text',
            WebkitTextFillColor: 'transparent',
            filter: 'drop-shadow(0 6px 32px rgba(5, 5, 8, 0.85))',
          }}
        >
          OCEAN
        </div>

        <div style={{ display: 'flex', alignItems: 'center', gap: 20 }}>
          <div
            style={{
              width: flankLineW,
              height: 1.5,
              background: `linear-gradient(90deg, rgba(60,236,224,0) 0%, ${COLORS.accentCyan} 100%)`,
            }}
          />
          <div
            style={{
              clipPath: `inset(0 ${tagWipe}% 0 0)`,
              backgroundColor: COLORS.inkWhite,
              color: COLORS.inkDark,
              padding: '9px 32px',
              fontFamily: FONTS.display,
              fontSize: 28,
              fontWeight: 700,
              letterSpacing: '0.24em',
              textIndent: '0.24em',
              lineHeight: 1,
              boxShadow: '0 8px 34px rgba(5, 5, 8, 0.55)',
            }}
          >
            LAUNCHER
          </div>
          <div
            style={{
              width: flankLineW,
              height: 1.5,
              background: `linear-gradient(90deg, ${COLORS.accentCoral} 0%, rgba(255,90,146,0) 100%)`,
            }}
          />
        </div>

        <div
          style={{
            marginTop: 8,
            fontFamily: FONTS.mono,
            fontSize: 18,
            letterSpacing: '0.26em',
            textIndent: '0.26em',
            color: COLORS.inkWhite,
            opacity: subOpacity,
            textShadow: '0 2px 18px rgba(5, 5, 8, 0.95)',
          }}
        >
          CLEAN ROOM &nbsp;·&nbsp; RUST + GPUI &nbsp;·&nbsp; ZERO BLOAT
        </div>
      </AbsoluteFill>
    </AbsoluteFill>
  );
};
