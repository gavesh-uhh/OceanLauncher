import React from 'react';
import { AbsoluteFill, Audio, Sequence, staticFile } from 'remotion';
import { SceneFinale } from './scenes/SceneFinale';
import { ScenePlayOpen } from './scenes/ScenePlayOpen';
import { ScenePorts } from './scenes/ScenePorts';
import { SceneSessions } from './scenes/SceneSessions';
import { SceneSettings } from './scenes/SceneSettings';
import { COLORS } from './theme';

export const OceanShowcase: React.FC = () => {
  return (
    <AbsoluteFill style={{ backgroundColor: COLORS.obsidian, overflow: 'hidden' }}>
      {/* Synchronized 20s Vice synthwave soundtrack + UI ticks */}
      <Audio src={staticFile('audio/ocean_theme.wav')} volume={0.85} />

      {/* 0.0s – 4.2s: Kinetic cold open -> Full-bleed HD wallpaper + PLAY blurred-black bottom gradient */}
      <Sequence from={0} durationInFrames={252}>
        <ScenePlayOpen />
      </Sequence>

      {/* 4.2s – 8.8s: PORTS menu with frosted Vice-plum blur + VODKA highlight */}
      <Sequence from={252} durationInFrames={276}>
        <ScenePorts />
      </Sequence>

      {/* 8.8s – 13.0s: SESSIONS live-drawing FPS / 1% low / CPU / RAM telemetry curves */}
      <Sequence from={528} durationInFrames={252}>
        <SceneSessions />
      </Sequence>

      {/* 13.0s – 16.6s: Authentic GTA VI SETTINGS screen with Off -> On pill toggle */}
      <Sequence from={780} durationInFrames={216}>
        <SceneSettings />
      </Sequence>

      {/* 16.6s – 20.0s: Full-bleed finale lockup */}
      <Sequence from={996} durationInFrames={204}>
        <SceneFinale />
      </Sequence>

      {/* Ultra-subtle atmospheric scan/grain polish */}
      <AbsoluteFill
        style={{
          pointerEvents: 'none',
          background:
            'radial-gradient(ellipse at center, rgba(0,0,0,0) 62%, rgba(5,5,8,0.34) 100%)',
        }}
      />
    </AbsoluteFill>
  );
};
