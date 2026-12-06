import fs from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';

function loadCssWithImports(filePath: string, seen = new Set<string>()): string {
  const abs = path.resolve(filePath);
  if (seen.has(abs)) return '';
  seen.add(abs);
  const raw = fs.readFileSync(abs, 'utf-8');
  return raw.replace(/^\s*@import\s+['"]([^'"]+)['"]\s*;\s*$/gm, (_m, rel: string) =>
    loadCssWithImports(path.resolve(path.dirname(abs), rel), seen),
  );
}

describe('Design Tokens & Visual Language (Phase 3)', () => {
  const cssPath = path.resolve(__dirname, 'styles.css');
  const css = loadCssWithImports(cssPath);

  it('defines all required design tokens in :root', () => {
    const requiredTokens = [
      '--bg',
      '--surface',
      '--surface-2',
      '--border',
      '--text',
      '--muted',
      '--primary',
      '--primary-hover',
      '--primary-ink',
      '--primary-soft',
      '--accent',
      '--accent-ink',
      '--accent-soft',
      '--success',
      '--success-soft',
      '--warning',
      '--warning-soft',
      '--danger',
      '--danger-soft',
      '--info',
      '--info-soft',
    ];
    for (const token of requiredTokens) {
      expect(css).toContain(`${token}:`);
    }
  });

  it('aliases legacy variable names for backwards compatibility', () => {
    expect(css).toMatch(/--blue:\s*var\(--info\)/);
    expect(css).toMatch(/--blue-soft:\s*var\(--info-soft\)/);
    expect(css).toMatch(/--teal:\s*var\(--muted\)/);
    expect(css).toMatch(/--gray-soft:\s*var\(--surface-2\)/);
  });

  it('defines spacing, radius, elevation, motion, and typography scales', () => {
    // Spacing
    for (const s of ['1', '2', '3', '4', '5', '6', '8', '10']) {
      expect(css).toContain(`--space-${s}:`);
    }
    // Radius
    for (const r of ['sm', 'lg', 'pill']) {
      expect(css).toContain(`--radius-${r}:`);
    }
    expect(css).toContain('--radius:');
    // Elevation
    expect(css).toContain('--shadow-sm:');
    expect(css).toContain('--shadow:');
    expect(css).toContain('--shadow-lg:');
    // Motion & Tap
    expect(css).toContain('--dur-fast:');
    expect(css).toContain('--dur:');
    expect(css).toContain('--ease:');
    expect(css).toContain('--tap:');
    // Font scale
    for (const fsSize of ['xs', 'sm', 'md', 'lg', 'xl', '2xl', '3xl']) {
      expect(css).toContain(`--fs-${fsSize}:`);
    }
  });

  it('sets base font-size to 106.25% and configures text scaling', () => {
    expect(css).toContain('font-size: 106.25%');
    expect(css).toContain("html[data-text='large']");
    expect(css).toContain("html[data-text='xlarge']");
    expect(css).toContain('body {');
    expect(css).toMatch(/body\s*\{[^}]*font-size:\s*var\(--fs-md\)/);
  });

  it('contains zero hex colors in any .tsx file in src/', () => {
    const hexPattern = /#[0-9a-fA-F]{3,8}\b/;
    const hits: string[] = [];
    const srcDir = path.resolve(__dirname);

    const scan = (dir: string) => {
      for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
        const full = path.join(dir, entry.name);
        if (entry.isDirectory()) {
          scan(full);
        } else if (entry.isFile() && entry.name.endsWith('.tsx')) {
          const content = fs.readFileSync(full, 'utf-8');
          const lines = content.split('\n');
          for (let i = 0; i < lines.length; i++) {
            if (hexPattern.test(lines[i])) {
              hits.push(`${entry.name}:${i + 1}: ${lines[i].trim()}`);
            }
          }
        }
      }
    };

    scan(srcDir);
    expect(hits).toEqual([]);
  });

  it('uses the logo kit app icon, brand colours and a white launch background', () => {
    const iconSvg = fs.readFileSync(path.resolve(__dirname, '../public/icon.svg'), 'utf-8');
    const kitIcon = fs.readFileSync(
      path.resolve(__dirname, '../../docs/brand/grace-ride-logo-kit/svg/grace-ride-app-icon.svg'),
      'utf-8',
    );
    expect(iconSvg).toBe(kitIcon);

    const indexHtml = fs.readFileSync(path.resolve(__dirname, '../index.html'), 'utf-8');
    // The browser bar matches the white top bar and splash (minimalist pass).
    expect(indexHtml).toContain('<meta name="theme-color" content="#FFFFFF" />');
    expect(indexHtml).toContain('<div id="splash"');
    // The splash must follow the theme saved in Settings, not just the device setting.
    expect(indexHtml).toContain('<script src="/theme-boot.js"></script>');
    expect(indexHtml.indexOf('/theme-boot.js')).toBeLessThan(indexHtml.indexOf('<div id="splash"'));
    expect(fs.readFileSync(path.resolve(__dirname, '../public/theme-boot.js'), 'utf-8')).toContain("'gr-prefs'");

    const manifest = fs.readFileSync(path.resolve(__dirname, '../public/manifest.webmanifest'), 'utf-8');
    expect(manifest).toContain('"theme_color": "#1F5DB4"');
    expect(manifest).toContain('"background_color": "#FFFFFF"'); // matches the white loading screen

    expect(css).toContain('--brand-red: #E8462F;');
    expect(css).toContain('--brand-blue: #1F5DB4;');
    // One accent: the logo's Ride blue. Grace red stays in the logo (--brand-red / --logo-red).
    expect(css).toMatch(/:root\s*\{[^}]*--primary:\s*#1F5DB4;/);
    expect(css).toMatch(/:root\s*\{[^}]*--accent:\s*var\(--primary\);/);
    expect(css).toMatch(/:root\s*\{[^}]*--brand-red:\s*#E8462F;/);
  });

  describe('minimalist rules (docs/TECHNICAL.md)', () => {
    const rootBlock = css.match(/:root\s*\{([^}]*)\}/)![1];
    const token = (name: string) => rootBlock.match(new RegExp(`${name}:\\s*([^;]+);`))?.[1].trim();

    it('uses no gradients', () => {
      expect(css).not.toMatch(/(linear|radial|conic)-gradient\(/);
    });

    it('draws page surfaces flat: no card shadow, one background', () => {
      expect(token('--shadow')).toBe('none');
      expect(token('--shadow-sm')).toBe('none');
      expect(token('--surface')).toBe(token('--bg'));
      const card = css.match(/\n\.card \{([^}]*)\}/)![1];
      expect(card).not.toMatch(/box-shadow/);
    });

    it('uses a single corner radius', () => {
      expect(token('--radius-sm')).toBe('8px');
      expect(token('--radius')).toBe('8px');
      expect(token('--radius-lg')).toBe('8px');
    });

    it('keeps text at 14px or larger', () => {
      expect(token('--fs-xs')).toBe(token('--fs-sm'));
      // 14px at the 17px root.
      expect(parseFloat(token('--fs-sm')!) * 17).toBeGreaterThanOrEqual(13.99);
    });

    it('accent does not change in dark mode on its own', () => {
      // --accent follows --primary, so the dark blocks must not redefine it.
      const darkBlocks = css.match(/data-theme='dark'\]\s*\{[^}]*\}/g)!.join('');
      expect(darkBlocks).not.toMatch(/--accent:/);
    });
  });

  it('draws logos with the inline mark, not the app-icon image', () => {
    const scan = (dir: string): string[] =>
      fs.readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
        const full = path.join(dir, e.name);
        if (e.isDirectory()) return scan(full);
        return e.name.endsWith('.tsx') && fs.readFileSync(full, 'utf-8').includes('src="/icon.svg"') ? [e.name] : [];
      });
    expect(scan(path.resolve(__dirname))).toEqual([]);
  });

  it('only uses CSS variables that are defined', () => {
    // An undefined var() silently drops the whole declaration (no border, no font, no colour).
    const files = (dir: string): string[] =>
      fs.readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
        const full = path.join(dir, e.name);
        if (e.isDirectory()) return files(full);
        return /\.(css|tsx)$/.test(e.name) ? [full] : [];
      });
    const defined = new Set([...css.matchAll(/(--[a-z0-9-]+)\s*:/g)].map((m) => m[1]));
    const undefinedVars = new Set<string>();
    for (const f of files(path.resolve(__dirname))) {
      const src = fs.readFileSync(f, 'utf-8');
      // var(--x, fallback) is fine: it has a value even when --x is unset.
      for (const m of src.matchAll(/var\((--[a-z0-9-]+)\s*\)/g)) {
        if (!defined.has(m[1])) undefinedVars.add(m[1]);
      }
    }
    expect([...undefinedVars].sort()).toEqual([]);
  });

  it('defines seasonal theme overrides for all four festive seasons while preserving normal', () => {
    for (const season of ['christmas', 'hari_raya', 'chinese_new_year', 'deepavali']) {
      expect(css).toContain(`:root[data-season='${season}']`);
      expect(css).toContain(`:root[data-theme='dark'][data-season='${season}']`);
    }
  });

  it('keeps mobile login transparent and lifts public wrappers above the seasonal overlay', () => {
    expect(css).toMatch(
      /@media\s*\(max-width:\s*639px\)\s*\{[^}]*:root\[data-season\]\s*\.login-split\s*\.auth-card\s*\{[^}]*background:\s*transparent;[^}]*backdrop-filter:\s*none;/s,
    );
    expect(css).toMatch(
      /:root\[data-season\]\s*\.card\s+\.card\s*\{[^}]*background:\s*transparent;/s,
    );
    expect(css).toMatch(
      /:root\[data-season\]\s*\.card\s+\.card,\s*:root\[data-season\]\s*\.stat-strip\s*>\s*\.card\.stat\s*\{[^}]*backdrop-filter:\s*none;/s,
    );
    for (const wrapper of [
      '.login-page-wrap',
      '.auth-page',
      '.terms-gate-page',
      '.not-found-page',
      '#root > .page-container',
    ]) {
      expect(css).toContain(`:root[data-season] ${wrapper}`);
    }
    expect(css).toMatch(
      /:root\[data-season\]\s*\.card,\s*:root\[data-season\]\s*\.focus-surface\s*\{[^}]*background:\s*var\(--season-card-bg\);/s,
    );

    const themeBoot = fs.readFileSync(path.resolve(__dirname, '../public/theme-boot.js'), 'utf-8');
    expect(themeBoot).toContain('#F3F8FC');
    expect(themeBoot).toContain('#0B1520');
    expect(themeBoot).toContain('#F5F7F5');
    expect(themeBoot).toContain('#0D1613');
    expect(themeBoot).toContain('#FAF6F3');
    expect(themeBoot).toContain('#171010');
    expect(themeBoot).toContain('#F6F4FA');
    expect(themeBoot).toContain('#120F1C');
  });
});
