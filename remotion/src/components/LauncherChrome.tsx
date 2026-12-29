import React from 'react';
import { COLORS, FONTS, TABS, TabName } from '../theme';

export const Keycap: React.FC<{ label: string }> = ({ label }) => (
  <div
    style={{
      padding: '3px 9px',
      border: `1px solid ${COLORS.hairlineStrong}`,
      backgroundColor: COLORS.keycapBg,
      fontFamily: FONTS.display,
      fontSize: 15,
      fontWeight: 700,
      letterSpacing: '0.04em',
      color: COLORS.inkWhite,
      lineHeight: 1.25,
    }}
  >
    {label}
  </div>
);

export const PromptItem: React.FC<{ label: string; keyLabel: string }> = ({
  label,
  keyLabel,
}) => (
  <div
    style={{
      display: 'flex',
      alignItems: 'center',
      gap: 9,
      opacity: 0.92,
    }}
  >
    <span
      style={{
        fontFamily: FONTS.display,
        fontSize: 16,
        fontWeight: 700,
        letterSpacing: '0.06em',
        color: COLORS.inkWhite,
      }}
    >
      {label}
    </span>
    <Keycap label={keyLabel} />
  </div>
);

export const TopNav: React.FC<{
  title: string;
  activeTab: TabName;
  opacity?: number;
}> = ({ title, activeTab, opacity = 1 }) => (
  <div
    style={{
      position: 'absolute',
      top: 0,
      left: 0,
      right: 0,
      padding: '34px 72px 16px 72px',
      display: 'flex',
      alignItems: 'flex-start',
      justifyContent: 'space-between',
      opacity,
      zIndex: 20,
    }}
  >
    <div style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
      <div
        style={{
          fontFamily: FONTS.display,
          fontSize: 34,
          fontWeight: 700,
          letterSpacing: '0.05em',
          color: COLORS.inkWhite,
          lineHeight: 1,
        }}
      >
        {title}
      </div>
      <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
        <Keycap label="Q" />
        <div style={{ width: 6 }} />
        <div style={{ display: 'flex', alignItems: 'center', gap: 4 }}>
          {TABS.map((tab) => {
            const active = tab === activeTab;
            return (
              <div
                key={tab}
                style={{
                  height: 38,
                  padding: '0 22px',
                  display: 'flex',
                  alignItems: 'center',
                  justifyContent: 'center',
                  backgroundColor: active ? COLORS.inkWhite : COLORS.tabInactiveBg,
                  color: active ? COLORS.inkDark : COLORS.inkWhite,
                  fontFamily: FONTS.display,
                  fontSize: 18,
                  fontWeight: 700,
                  letterSpacing: '0.05em',
                }}
              >
                {tab}
              </div>
            );
          })}
        </div>
        <div style={{ width: 6 }} />
        <Keycap label="E" />
      </div>
    </div>

    {/* Native-style crisp window control glyphs */}
    <div style={{ display: 'flex', alignItems: 'center', gap: 2, opacity: 0.9 }}>
      <div
        style={{
          width: 48,
          height: 38,
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'center',
        }}
      >
        <div style={{ width: 14, height: 1.5, backgroundColor: COLORS.inkWhite }} />
      </div>
      <div
        style={{
          width: 48,
          height: 38,
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'center',
        }}
      >
        <div
          style={{
            width: 13,
            height: 13,
            border: `1.5px solid ${COLORS.inkWhite}`,
          }}
        />
      </div>
      <div
        style={{
          width: 48,
          height: 38,
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'center',
        }}
      >
        <svg width="14" height="14" viewBox="0 0 14 14" fill="none">
          <path
            d="M2 2L12 12M12 2L2 12"
            stroke={COLORS.inkWhite}
            strokeWidth="1.6"
          />
        </svg>
      </div>
    </div>
  </div>
);

export const BottomBar: React.FC<{
  status?: string;
  prompts: Array<{ label: string; keyLabel: string }>;
  opacity?: number;
}> = ({ status, prompts, opacity = 1 }) => (
  <div
    style={{
      position: 'absolute',
      bottom: 0,
      left: 0,
      right: 0,
      padding: '28px 72px',
      display: 'flex',
      alignItems: 'center',
      justifyContent: 'space-between',
      opacity,
      zIndex: 20,
    }}
  >
    <div
      style={{
        fontFamily: FONTS.body,
        fontSize: 18,
        color: COLORS.inkSoft,
        letterSpacing: '0.01em',
      }}
    >
      {status ?? ''}
    </div>
    <div style={{ display: 'flex', alignItems: 'center', gap: 30 }}>
      {prompts.map((p) => (
        <PromptItem key={p.label} label={p.label} keyLabel={p.keyLabel} />
      ))}
    </div>
  </div>
);

/** The single rounded element matching GTA VI's real settings screen: the Off/On pill switch. */
export const GtaToggle: React.FC<{
  progress: number; // 0 = Off, 1 = On
  selected: boolean;
}> = ({ progress, selected }) => {
  const clamped = Math.max(0, Math.min(1, progress));
  const isOn = clamped >= 0.5;
  const trackBg = selected
    ? isOn
      ? COLORS.inkDark
      : 'rgba(22, 10, 29, 0.16)'
    : isOn
      ? COLORS.toggleOnBg
      : COLORS.toggleOffBg;
  const knobBg = selected
    ? COLORS.inkWhite
    : isOn
      ? COLORS.vicePlumMid
      : 'rgba(255, 255, 255, 0.85)';
  const knobX = 3 + clamped * 29;

  return (
    <div style={{ display: 'flex', alignItems: 'center', gap: 14 }}>
      <span
        style={{
          fontFamily: FONTS.body,
          fontSize: 20,
          fontWeight: selected ? 600 : 400,
          color: selected ? COLORS.inkDark : COLORS.inkWhite,
          minWidth: 34,
          textAlign: 'right',
        }}
      >
        {isOn ? 'On' : 'Off'}
      </span>
      <div
        style={{
          position: 'relative',
          width: 60,
          height: 30,
          borderRadius: 999,
          backgroundColor: trackBg,
          border: `1.5px solid ${selected ? 'rgba(22, 10, 29, 0.34)' : COLORS.hairlineStrong}`,
          boxSizing: 'border-box',
        }}
      >
        <div
          style={{
            position: 'absolute',
            top: 3,
            left: knobX,
            width: 21,
            height: 21,
            borderRadius: 999,
            backgroundColor: knobBg,
          }}
        />
      </div>
    </div>
  );
};

export const GtaRow: React.FC<{
  label: string;
  value?: string;
  counter?: string;
  hasArrows?: boolean;
  toggleProgress?: number;
  selected?: boolean;
  highlightOpacity?: number;
}> = ({
  label,
  value,
  counter,
  hasArrows,
  toggleProgress,
  selected = false,
  highlightOpacity,
}) => {
  const activeAmt = highlightOpacity ?? (selected ? 1 : 0);
  const fg = activeAmt > 0.5 ? COLORS.inkDark : COLORS.inkWhite;
  const fgMuted = activeAmt > 0.5 ? COLORS.inkDarkMuted : COLORS.inkMuted;

  return (
    <div
      style={{
        position: 'relative',
        width: '100%',
        height: 62,
        padding: '0 20px',
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'space-between',
        borderBottom: `1px solid ${activeAmt > 0.5 ? 'transparent' : COLORS.hairline}`,
        boxSizing: 'border-box',
      }}
    >
      {/* Solid 0px white selection bar */}
      {activeAmt > 0.01 && (
        <div
          style={{
            position: 'absolute',
            inset: 0,
            background: `linear-gradient(90deg, ${COLORS.inkWhite} 0%, ${COLORS.whiteBarEdge} 100%)`,
            opacity: activeAmt,
          }}
        />
      )}
      <span
        style={{
          position: 'relative',
          fontFamily: FONTS.body,
          fontSize: 22,
          fontWeight: activeAmt > 0.5 ? 600 : 400,
          color: fg,
        }}
      >
        {label}
      </span>
      <div
        style={{
          position: 'relative',
          display: 'flex',
          alignItems: 'center',
          gap: 18,
        }}
      >
        {value && (
          <span
            style={{
              fontFamily: FONTS.body,
              fontSize: 21,
              fontWeight: activeAmt > 0.5 ? 600 : 400,
              color: fg,
            }}
          >
            {value}
          </span>
        )}
        {counter && (
          <span
            style={{
              fontFamily: FONTS.mono,
              fontSize: 17,
              color: fgMuted,
            }}
          >
            {counter}
          </span>
        )}
        {hasArrows && (
          <span
            style={{
              fontFamily: FONTS.display,
              fontSize: 20,
              fontWeight: 700,
              color: fgMuted,
              letterSpacing: '0.25em',
            }}
          >
            &lt;&gt;
          </span>
        )}
        {toggleProgress !== undefined && (
          <GtaToggle progress={toggleProgress} selected={activeAmt > 0.5} />
        )}
      </div>
    </div>
  );
};

export const GtaDetailHeader: React.FC<{ title: string }> = ({ title }) => (
  <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
    <div
      style={{
        fontFamily: FONTS.display,
        fontSize: 30,
        fontWeight: 700,
        letterSpacing: '0.05em',
        color: COLORS.inkWhite,
      }}
    >
      {title}
    </div>
    <div
      style={{
        width: '100%',
        height: 1,
        backgroundColor: COLORS.hairlineStrong,
      }}
    />
  </div>
);

export const GtaMetric: React.FC<{
  value: string;
  label: string;
  accent?: string;
}> = ({ value, label, accent }) => (
  <div style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
    <div
      style={{
        fontFamily: FONTS.display,
        fontSize: 38,
        fontWeight: 700,
        color: accent ?? COLORS.inkWhite,
        lineHeight: 1,
        fontVariantNumeric: 'tabular-nums',
      }}
    >
      {value}
    </div>
    <div
      style={{
        fontFamily: FONTS.display,
        fontSize: 15,
        fontWeight: 700,
        letterSpacing: '0.08em',
        color: COLORS.inkMuted,
      }}
    >
      {label}
    </div>
  </div>
);

export const GtaActionButton: React.FC<{
  label: string;
  primary?: boolean;
}> = ({ label, primary = false }) => (
  <div
    style={{
      height: 52,
      padding: '0 28px',
      display: 'flex',
      alignItems: 'center',
      justifyContent: 'center',
      backgroundColor: primary ? COLORS.inkWhite : COLORS.tabInactiveBg,
      border: `1px solid ${primary ? COLORS.inkWhite : COLORS.hairline}`,
      color: primary ? COLORS.inkDark : COLORS.inkWhite,
      fontFamily: FONTS.display,
      fontSize: 19,
      fontWeight: 700,
      letterSpacing: '0.05em',
    }}
  >
    {label}
  </div>
);

export const GtaCounter: React.FC<{ current: number; total: number }> = ({
  current,
  total,
}) => (
  <div
    style={{
      fontFamily: FONTS.mono,
      fontSize: 18,
      color: COLORS.inkSoft,
      letterSpacing: '0.04em',
      fontVariantNumeric: 'tabular-nums',
    }}
  >
    {current} &nbsp;/&nbsp; {total}
  </div>
);
