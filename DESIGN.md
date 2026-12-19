# Design

Main color: **Raspberry orchid `#BF3A97`**. Clean UI, mostly neutral, pink for emphasis.

## Palette

| Token | Name | Hex | Use |
|---|---|---|---|
| `brand-100` | Cotton candy | `#F08CD0` | Decoration, illustrations, charts |
| `brand-200` | Orchid pink | `#E673C1` | Primary in dark mode, highlights |
| `brand-300` | Bubble magenta | `#DB5CB3` | Icons, large accents |
| `brand-400` | Hot orchid | `#CF48A6` | Focus rings, active indicators |
| `brand-500` | Raspberry orchid | `#BF3A97` | **Primary**: buttons, links, selected states |
| `brand-600` | Deep magenta | `#A92F86` | Primary hover and pressed |

## Semantic colors

| Token | Light | Dark |
|---|---|---|
| `primary` | `#BF3A97` | `#E673C1` |
| `primary-hover` | `#A92F86` | `#F08CD0` |
| `on-primary` | `#FFFFFF` | `#33082A` |
| `primary-subtle` | `#FCEEF8` | `#3A1831` |
| `focus-ring` | `#CF48A6` | `#F08CD0` |
| `background` | `#FFFCFE` | `#141013` |
| `surface` | `#FFFFFF` | `#1E181D` |
| `border` | `#EDE3EA` | `#352C33` |
| `text` | `#231C21` | `#F5EFF3` |
| `text-muted` | `#6E636B` | `#B3A6B0` |
| `success` | `#1F7A4D` | `#5CC991` |
| `warning` | `#8A5A00` | `#E5B454` |
| `danger` | `#C0362C` | `#F07B72` |

## Rules

- Use semantic tokens in components. Never hardcode hex values.
- About 90% neutral, 10% pink. One primary button per view.
- Links and small pink text on light backgrounds: `brand-500` or `brand-600` only. `brand-100` to `brand-300` are too light to read.
- Selected rows, badges, soft callouts: `primary-subtle` background.
- Keep `danger` for errors and destructive actions. Never use pink for them.
- No gradients, glassmorphism, emoji as icons, or cards inside cards.

## Shape and type

- Radius: 8px controls, 12px cards, full for pills and avatars
- Spacing: 4, 8, 12, 16, 24, 32, 48
- Borders: 1px `border`. Shadows only on menus and modals
- Font: project font if set, otherwise Inter. Body 14-16px, weights 400, 500, 600
- Transitions: 150ms ease-out, respect `prefers-reduced-motion`

## States

- Every interactive element has hover, focus-visible, active and disabled states.
- Every data view has loading, empty and error states.
- Support mobile from 360px wide.

## Project overrides (ac-gui, user-approved)

- Dark base with pink/magenta accent `#FF2E93` (hover `#FF5AA8`). The user's style wins over the palette above.
- Larger window: default 1280x820, min 960x640. Panels fill the window, no dead whitespace.
- Spacing constants in `crates/ac-gui/src/theme.rs`: 4, 8, 12, 16, 24.
- Animations: hover glow and lift, selection fade, shimmer progress bar (determinate while staging, full-width shimmer while compressing), pulsing Pack button.
- Ignored (stock) cars: hidden by default; when shown they are dimmed, non-selectable, with an "Unignore" chip. Tagline: "Every modded car sound, one archive".
