import React from 'react';
import { Composition } from 'remotion';
import { OceanShowcase } from './OceanShowcase';

export const RemotionRoot: React.FC = () => {
  return (
    <Composition
      id="OceanShowcase"
      component={OceanShowcase}
      durationInFrames={1200}
      fps={60}
      width={1920}
      height={1080}
    />
  );
};
