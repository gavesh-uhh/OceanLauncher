import React from 'react';
import {
  AbsoluteFill,
  Easing,
  Img,
  interpolate,
  staticFile,
  useCurrentFrame,
} from 'remotion';
import { BottomBar, TopNav } from '../components/LauncherChrome';
import { COLORS, FONTS } from '../theme';

const CornerBrackets: React.FC<{ opacity: number; inset?: number }> = ({
  opacity,
  inset = 48,
}) => {
  const len = 28;
  const stroke = `1.5px solid rgba(255, 255, 255, 0.42)`;
  const base: React.CSSProperties = {
    position: 'absolute',
    width: len,
    height: len,
    opacity,
  };
  return (
    <>
      <div style={{ ...base, top: inset, left: inset, borderTop: stroke, borderLeft: stroke }} />
      <div style={{ ...base, top: inset, right: inset, borderTop: stroke, borderRight: stroke }} />
      <div style={{ ...base, bottom: inset, left: inset, borderBottom: stroke, borderLeft: stroke }} />
      <div style={{ ...base, bottom: inset, right: inset, borderBottom: stroke, borderRight: stroke }} />
    </>
  );
};

export const ScenePlayOpen: React.FC = () => {
  const frame = useCurrentFrame();

  // --- Rich Atmospheric Cold-Open (frames 0 -> 82) ---
  const introOpacity = interpolate(frame, [0, 8, 60, 82], [0, 1, 1, 0], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.out(Easing.cubic),
  });

  // Silhouette artwork slow drift
  const introBgScale = interpolate(frame, [0, 82], [1.08, 1.01], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.out(Easing.cubic),
  });

  // Diagonal Vice shimmer sweep across intro lockup (frames 10 -> 58)
  const shimmerX = interpolate(frame, [10, 56], [-42, 142], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.inOut(Easing.cubic),
  });

  // Giant "OCEAN" upward clip-mask reveal + tracking settle
  const oceanClip = interpolate(frame, [2, 24], [100, 0], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.out(Easing.exp),
  });
  const oceanY = interpolate(frame, [2, 26], [34, 0], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.out(Easing.exp),
  });
  const oceanTrack = interpolate(frame, [0, 54], [0.28, 0.14], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.out(Easing.cubic),
  });

  // Solid pure-white 0px "LAUNCHER" tag horizontal wipe left -> right
  const tagWipe = interpolate(frame, [12, 34], [100, 0], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.out(Easing.exp),
  });

  // Opposing cyan & magenta 1px architectural hairlines flanking the tag
  const flankLineW = interpolate(frame, [14, 42], [0, 210], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.out(Easing.exp),
  });

  const kickerOpacity = interpolate(frame, [22, 40], [0, 1], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
  });
  const hudMetaOpacity = interpolate(frame, [8, 28, 56, 70], [0, 0.82, 0.82, 0], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
  });

  // Horizontal light-bar flash bridging intro -> live PLAY wallpaper (frames 60 -> 88)
  const flashOpacity = interpolate(frame, [58, 68, 86], [0, 0.88, 0], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
  });
  const flashHeight = interpolate(frame, [58, 68, 86], [2, 18, 2], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
  });

  // --- Reveal full-bleed HD wallpaper (frames 56 -> 92) ---
  const wallReveal = interpolate(frame, [54, 86], [0, 1], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.out(Easing.cubic),
  });
  const zoomA = interpolate(frame, [54, 96, 178], [1.09, 1.0, 1.045], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.out(Easing.cubic),
  });
  const zoomB = interpolate(frame, [158, 252], [1.01, 1.055], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
  });

  // Clean [W] wallpaper cycle crossfade at frame 165 (2.75s)
  const wallBMix = interpolate(frame, [160, 180], [0, 1], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.inOut(Easing.cubic),
  });

  // UI chrome fades in cleanly right after wallpaper reveals
  const chromeOpacity = interpolate(frame, [70, 96], [0, 1], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.out(Easing.cubic),
  });
  const playRise = interpolate(frame, [74, 102], [24, 0], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.out(Easing.exp),
  });
  const playOpacity = interpolate(frame, [74, 98], [0, 1], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
  });

  const wallBadgeFlash = interpolate(frame, [160, 170, 206, 224], [0, 1, 1, 0], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
  });

  const exitOpacity = interpolate(frame, [238, 252], [1, 0], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
    easing: Easing.in(Easing.cubic),
  });

  return (
    <AbsoluteFill style={{ backgroundColor: '#09040E', opacity: exitOpacity }}>
      {/* Layer 0: Full-bleed HD GTA VI wallpapers + seamless blurred-black bottom gradient */}
      <AbsoluteFill style={{ opacity: wallReveal }}>
        <AbsoluteFill style={{ opacity: 1 - wallBMix }}>
          <Img
            src={staticFile('wallpapers/wall_02.jpg')}
            style={{
              width: '100%',
              height: '100%',
              objectFit: 'cover',
              transform: `scale(${zoomA})`,
            }}
          />
          <Img
            src={staticFile('wallpapers/wall_02_play_blur.png')}
            style={{
              position: 'absolute',
              inset: 0,
              width: '100%',
              height: '100%',
              objectFit: 'cover',
            }}
          />
        </AbsoluteFill>

        {wallBMix > 0.001 && (
          <AbsoluteFill style={{ opacity: wallBMix }}>
            <Img
              src={staticFile('wallpapers/wall_01.jpg')}
              style={{
                width: '100%',
                height: '100%',
                objectFit: 'cover',
                transform: `scale(${zoomB})`,
              }}
            />
            <Img
              src={staticFile('wallpapers/wall_01_play_blur.png')}
              style={{
                position: 'absolute',
                inset: 0,
                width: '100%',
                height: '100%',
                objectFit: 'cover',
              }}
            />
          </AbsoluteFill>
        )}

        <div
          style={{
            position: 'absolute',
            top: 0,
            left: 0,
            right: 0,
            height: 180,
            background: `linear-gradient(180deg, ${COLORS.scrimTop} 0%, rgba(0,0,0,0) 100%)`,
          }}
        />
      </AbsoluteFill>

      {/* Top Navigation Rail */}
      <TopNav title="OCEAN" activeTab="PLAY" opacity={chromeOpacity} />

      {/* Bottom-left sharp 0px PLAY button floating inside the seamless blurred-black zone */}
      <div
        style={{
          position: 'absolute',
          left: 72,
          bottom: 106,
          display: 'flex',
          flexDirection: 'column',
          alignItems: 'flex-start',
          gap: 16,
          opacity: playOpacity,
          transform: `translateY(${playRise}px)`,
          zIndex: 20,
        }}
      >
        <div
          style={{
            display: 'flex',
            alignItems: 'center',
            gap: 10,
            fontFamily: FONTS.display,
            fontSize: 19,
            fontWeight: 700,
            letterSpacing: '0.10em',
            color: COLORS.inkSoft,
          }}
        >
          <div
            style={{
              width: 9,
              height: 9,
              backgroundColor: COLORS.accentCyan,
            }}
          />
          <span>VODKA &nbsp;·&nbsp; V0.9.2</span>
        </div>
        <div
          style={{
            height: 70,
            padding: '0 78px',
            backgroundColor: COLORS.inkWhite,
            color: COLORS.inkDark,
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'center',
            fontFamily: FONTS.display,
            fontSize: 30,
            fontWeight: 700,
            letterSpacing: '0.08em',
          }}
        >
          PLAY
        </div>
      </div>

      {/* Bottom contextual key prompts */}
      <BottomBar
        status={
          wallBadgeFlash > 0.05 ? 'Wallpaper 2 / 6  ·  HD Leonida Artwork' : ''
        }
        prompts={[
          { label: 'WALLPAPER', keyLabel: 'W' },
          { label: 'OPTIONS', keyLabel: 'O' },
          { label: 'CONSOLE', keyLabel: 'C' },
        ]}
        opacity={chromeOpacity}
      />

      {/* === UPGRADED CINEMATIC OPENING CARD === */}
      {introOpacity > 0.005 && (
        <AbsoluteFill
          style={{
            backgroundColor: '#09040E',
            opacity: introOpacity,
            overflow: 'hidden',
            zIndex: 40,
          }}
        >
          {/* Dark atmospheric GTA VI poster silhouette */}
          <Img
            src={staticFile('wallpapers/wall_05.jpg')}
            style={{
              position: 'absolute',
              inset: 0,
              width: '100%',
              height: '100%',
              objectFit: 'cover',
              opacity: 0.25,
              filter: 'saturate(1.38) contrast(1.18) blur(3px)',
              transform: `scale(${introBgScale})`,
            }}
          />

          {/* Deep Vice plum-magenta & Leonida cyan atmospheric light glows */}
          <div
            style={{
              position: 'absolute',
              inset: 0,
              background:
                'radial-gradient(ellipse 60% 55% at 78% 18%, rgba(164, 75, 154, 0.36) 0%, rgba(164,75,154,0) 70%), radial-gradient(ellipse 52% 50% at 20% 86%, rgba(60, 236, 224, 0.24) 0%, rgba(60,236,224,0) 68%), radial-gradient(circle at 50% 50%, rgba(9,4,14,0.30) 0%, rgba(9,4,14,0.88) 100%)',
            }}
          />

          {/* Subtle diagonal light-streak shimmer */}
          <div
            style={{
              position: 'absolute',
              top: '-25%',
              bottom: '-25%',
              left: `${shimmerX}%`,
              width: 240,
              transform: 'skewX(-22deg)',
              background:
                'linear-gradient(90deg, rgba(255,255,255,0) 0%, rgba(255,255,255,0.09) 50%, rgba(255,255,255,0) 100%)',
              pointerEvents: 'none',
            }}
          />

          {/* Crisp architectural 0px corner brackets */}
          <CornerBrackets opacity={hudMetaOpacity} inset={52} />

          {/* Corner monospace HUD micro-labels */}
          <div
            style={{
              position: 'absolute',
              top: 64,
              left: 96,
              fontFamily: FONTS.mono,
              fontSize: 13,
              letterSpacing: '0.20em',
              color: 'rgba(237, 227, 242, 0.72)',
              opacity: hudMetaOpacity,
            }}
          >
            25.76° N &nbsp;·&nbsp; 80.19° W &nbsp;//&nbsp; LEONIDA
          </div>
          <div
            style={{
              position: 'absolute',
              top: 64,
              right: 96,
              fontFamily: FONTS.mono,
              fontSize: 13,
              letterSpacing: '0.20em',
              color: 'rgba(60, 236, 224, 0.85)',
              opacity: hudMetaOpacity,
            }}
          >
            NATIVE RUST + GPUI
          </div>
          <div
            style={{
              position: 'absolute',
              bottom: 64,
              left: 96,
              fontFamily: FONTS.mono,
              fontSize: 13,
              letterSpacing: '0.20em',
              color: 'rgba(206, 183, 216, 0.65)',
              opacity: hudMetaOpacity,
            }}
          >
            BUILD 0.1.0 &nbsp;//&nbsp; CLEAN ROOM
          </div>
          <div
            style={{
              position: 'absolute',
              bottom: 64,
              right: 96,
              fontFamily: FONTS.mono,
              fontSize: 13,
              letterSpacing: '0.20em',
              color: 'rgba(206, 183, 216, 0.65)',
              opacity: hudMetaOpacity,
            }}
          >
            62 MS COLD START
          </div>

          {/* Center signature OCEAN + solid white 0px LAUNCHER lockup */}
          <AbsoluteFill
            style={{
              display: 'flex',
              flexDirection: 'column',
              alignItems: 'center',
              justifyContent: 'center',
              gap: 18,
            }}
          >
            {/* Subtle backlit glow directly behind the wordmark */}
            <div
              style={{
                position: 'absolute',
                width: 820,
                height: 220,
                background:
                  'radial-gradient(ellipse at center, rgba(164, 75, 154, 0.30) 0%, rgba(60, 236, 224, 0.10) 45%, rgba(0,0,0,0) 75%)',
                pointerEvents: 'none',
              }}
            />

            {/* Giant condensed OCEAN wordmark with metallic lavender-white fill */}
            <div
              style={{
                clipPath: `inset(${oceanClip}% 0% 0% 0%)`,
                transform: `translateY(${oceanY}px)`,
                fontFamily: FONTS.display,
                fontSize: 136,
                fontWeight: 700,
                lineHeight: 0.92,
                letterSpacing: `${oceanTrack}em`,
                textIndent: `${oceanTrack}em`,
                background:
                  'linear-gradient(180deg, #FFFFFF 0%, #F4ECFA 62%, #D4B7E2 100%)',
                WebkitBackgroundClip: 'text',
                WebkitTextFillColor: 'transparent',
                filter: 'drop-shadow(0 12px 42px rgba(164, 75, 154, 0.38))',
              }}
            >
              OCEAN
            </div>

            {/* Opposing cyan/magenta hairlines + signature 0px solid white LAUNCHER tag */}
            <div
              style={{
                display: 'flex',
                alignItems: 'center',
                gap: 20,
              }}
            >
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
                  boxShadow: '0 8px 34px rgba(255, 255, 255, 0.22)',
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

            {/* Clean monospace kicker */}
            <div
              style={{
                marginTop: 8,
                fontFamily: FONTS.mono,
                fontSize: 16,
                letterSpacing: '0.26em',
                textIndent: '0.26em',
                color: COLORS.inkSoft,
                opacity: kickerOpacity,
              }}
            >
              CLEAN-ROOM GTA VI FRONTEND &nbsp;·&nbsp; ZERO BLOAT
            </div>
          </AbsoluteFill>
        </AbsoluteFill>
      )}

      {/* Crisp horizontal cyan-white transition flash into PLAY screen */}
      {flashOpacity > 0.01 && (
        <div
          style={{
            position: 'absolute',
            left: 0,
            right: 0,
            top: '50%',
            height: flashHeight,
            transform: 'translateY(-50%)',
            background: `linear-gradient(90deg, rgba(60,236,224,0) 0%, ${COLORS.accentCyan} 28%, ${COLORS.inkWhite} 50%, ${COLORS.accentCoral} 72%, rgba(255,90,146,0) 100%)`,
            opacity: flashOpacity,
            boxShadow: '0 0 38px rgba(60, 236, 224, 0.55)',
            zIndex: 50,
            pointerEvents: 'none',
          }}
        />
      )}
    </AbsoluteFill>
  );
};
