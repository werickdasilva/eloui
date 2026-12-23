# eloui — Roadmap de evolução

Guia de próximas adições à biblioteca. Organizado por fases, da refatoração
estrutural aos componentes compostos.

## Status atual (v0.1.0 publicada)

**Publicado no crates.io**: `eloui`, `eloui_theme`, `eloui_icon`, `eloui_icons`.

- ~25 views públicas: button, icon_button, menu, tag, checkbox, radio(+group),
  switch, selector, list_view, tabs, text_input(+password), text_area,
  progress(+circular), spinner, alert_banner, badge, toast, card, empty_state,
  skeleton, avatar(+group), divider, text, icon, dialog, popover, tooltip,
  scroll_area
- Tema reativo (`eloui_theme`), a11y via AccessKit auditada, 374 testes,
  CI com fmt/clippy/test/doc, branch protection na `main`

---

## Fase 0 — Refatoração estrutural: `eloui_base`

Separar os **widgets** (Masonry) das **views** (Xilem), espelhando a
arquitetura do próprio Xilem/Masonry.

**Motivação**: hoje `crates/eloui` mistura widgets e views na mesma crate.
Separar permite que usuários avancados usem os widgets diretamente sem a
camada de views, e deixa claro o contrato público.

**Tarefas**:

- [ ] Criar `crates/eloui_base` movendo `src/widgets/` e a infra de widgets
      (`test_support`, helpers compartilhados)
- [ ] `eloui` passa a depender de `eloui_base` e re-exporta o que for
      necessário para compatibilidade
- [ ] Atualizar imports internos, exemplos e testes
- [ ] Publicar `eloui_base` no crates.io e bump de versão do `eloui`
- [ ] Documentar no CONTRIBUTING.md a nova divisão (widget em `eloui_base`,
      view em `eloui`)

---

## Fase 1 — Widgets fundamentais que faltam

Priorizados por impacto em apps reais (CRUD, formulários, navegação).

| Widget | Por quê | Complexidade |
| ------ | ------- | ------------ |
| `FormField` | Label + input + helper/error genérico; hoje cada input resolve sozinho | Baixa — composição de views |
| `Link` | Navegação textual; base para breadcrumbs e conteúdo rico | Baixa |
| `Accordion`/`Disclosure` | Seções colapsáveis; base para settings e FAQs | Média |
| `ToggleButton`/`ButtonGroup` | Seleção única/múltipla estilizada como botões | Média |
| `Pagination` | Composição de botões + texto; pode ser view pura | Baixa |
| `Breadcrumbs` | Flex de links + separadores | Baixa |
| Multi-select / `Combobox` | Estende `Selector` com múltipla escolha e busca | Média-Alta |
| `OTPInput`/`PinInput` | Fluxo de autenticação comum | Média |

---

## Fase 2 — Componentes compostos e dados

| Widget | Notas |
| ------ | ----- |
| `DataTable` | Tabela com colunas, ordenação, seleção — sem virtualização no início |
| `DatePicker`/`Calendar` | Picker de data com visual de calendário |
| `ColorPicker` | Seletor de cor (svguir com `eloui_icon`) |
| `CommandPalette` | Busca global estilo Spotlight/Ctrl+K sobre `Menu` |
| `Stepper`/`Wizard` | Fluxo multi-etapas |
| `TransferList` | Lista dual (mover itens entre dois painéis) |
| `ResizablePanels` | Split view arrastável |
| `ContextMenu` | `Menu` já existe; falta trigger por right-click |

---
| Infra / polish | Notas |
| --------------- | ----- |
| Animações de overlay | Fade/slide em abertura/fechamento de `Overlay` (Dialog, Popover, Toast, Tooltip) |
| Virtualização | `ListView`/`DataTable` para listas grandes |
| Focus trap | Completar no `Dialog` (focus circula dentro do painel) |
| `SelectorItem` a11y | Expor `selected` no subwindow do menu |
| Estado `expanded` do Popover | Sincronizar quando overlay fecha sozinho |
| Ícones | Expandir `eloui_icons` sob demanda ou documentar integração com sets completos |
| Editor rich text | Maior item — provavelmente crate separada ou feature opcional |

---

## Convenções para novos widgets

Seguir o CONTRIBUTING.md:

1. Widget em `eloui_base/src/widgets/<name>.rs` (após Fase 0) ou
   `eloui/src/widgets/` (antes)
2. View em `eloui/src/view/<name>.rs` com builder snake_case + tema via
   `eloui_theme`
3. A11y: `Role`, `disabled`, estados relevantes, `request_accessibility_update()`
   nos setters
4. Testes de interação com o harness Masonry
5. Exemplo `examples/<name>.rs` envolto em `scroll_area`
6. Entrada no README (tabela de componentes) + doc comments sem links
   para itens privados
