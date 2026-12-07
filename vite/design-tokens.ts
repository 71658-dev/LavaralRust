import { existsSync, readFileSync, unwatchFile, watchFile, writeFileSync } from 'node:fs';
import type { Plugin } from 'vite';

const source = 'design/tokens.css';
const target = 'resources/css/tokens.css';

// Tailwind turns these namespaces into utilities (bg-accent, font-display, rounded-lg...); the rest stay plain variables.
const themeNamespaces = ['--color-', '--font-', '--radius-'];

/**
 * Keeps resources/css/tokens.css in step with the design handoff's tokens.css.
 * Only the :root custom properties are copied: the handoff's Google Fonts import would break the CSP
 * (fonts are self-hosted), and its base rules are layout decisions that belong in app.css.
 */
export function designTokens(): Plugin {
    const sync = () => {
        if (!existsSync(source)) return;
        const css = render(readFileSync(source, 'utf8'));
        if (!existsSync(target) || readFileSync(target, 'utf8') !== css) writeFileSync(target, css);
    };

    return {
        name: 'design-tokens',
        buildStart: sync,
        configureServer(server) {
            // design/ is a VirtualBox shared folder: edits made on the host raise no file events, so poll it.
            watchFile(source, { interval: 1000 }, sync);
            server.httpServer?.once('close', () => unwatchFile(source));
        },
    };
}

function render(css: string): string {
    const root = css.replace(/\/\*[\s\S]*?\*\//g, '').match(/:root\s*\{([^}]*)\}/)?.[1] ?? '';
    const declarations = [...root.matchAll(/(--[\w-]+)\s*:\s*([^;]+);/g)].map(([, name, value]) => [
        name,
        name.startsWith('--font-') ? selfHosted(value.trim()) : value.trim(),
    ]);

    const block = (selector: string, entries: string[][]) =>
        `${selector} {\n${entries.map(([name, value]) => `    ${name}: ${value};`).join('\n')}\n}\n`;
    const isTheme = ([name]: string[]) => themeNamespaces.some((prefix) => name.startsWith(prefix));

    return [
        `/* Generated from ${source} by vite/design-tokens.ts. Edit the design file, not this one. */\n`,
        block('@theme', declarations.filter(isTheme)),
        block(
            ':root',
            declarations.filter((entry) => !isTheme(entry)),
        ),
    ].join('\n');
}

/** Puts the @fontsource "<Family> Variable" face first, ahead of the family the design names. */
function selfHosted(stack: string): string {
    const [first, ...rest] = stack.split(',').map((family) => family.trim());
    const name = first.replace(/^["']|["']$/g, '');
    if (/^(system-ui|ui-\w+|sans-serif|serif|monospace)$/.test(name)) return stack;
    return [`'${name} Variable'`, `'${name}'`, ...rest].join(', ');
}
