// Exact OceanLauncher design tokens — Vice plum-magenta blur, 0px sharp white bars.
export const COLORS = {
  inkWhite: '#FFFFFF',
  inkSoft: '#EDE3F2',
  inkMuted: '#CEB7D8',
  inkDark: '#160A1D',
  inkDarkMuted: '#4A3157',

  vicePlumDeep: '#261032',
  vicePlumMid: '#5E2866',
  viceMagenta: '#A44B9A',

  accentCyan: '#3CECE0',
  accentCoral: '#FF5A92',
  okMint: '#4CF2A8',
  warnAmber: '#FFBE62',
  dangerRed: '#FF5470',

  hairline: 'rgba(255, 255, 255, 0.21)',
  hairlineStrong: 'rgba(255, 255, 255, 0.40)',
  tabInactiveBg: 'rgba(255, 255, 255, 0.14)',
  rowHoverBg: 'rgba(255, 255, 255, 0.08)',
  toggleOffBg: 'rgba(255, 255, 255, 0.19)',
  toggleOnBg: 'rgba(255, 255, 255, 0.93)',
  scrimTop: 'rgba(21, 8, 30, 0.53)',
  menuVeil: 'rgba(43, 16, 55, 0.22)',
  keycapBg: 'rgba(255, 255, 255, 0.15)',
  whiteBarEdge: 'rgba(255, 255, 255, 0.85)',
  obsidian: '#050508',
} as const;

export const FONTS = {
  display: '"Bahnschrift", "Segoe UI Variable Display", "Segoe UI", sans-serif',
  body: '"Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif',
  mono: '"Cascadia Mono", "Consolas", monospace',
} as const;

export const TABS = ['PLAY', 'PORTS', 'SESSIONS', 'SAVES', 'SETTINGS'] as const;
export type TabName = (typeof TABS)[number];
