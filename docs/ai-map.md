# FilmCraft | Mapa de navegação para IA

Use o sintoma ou o nome da tela para escolher uma linha nas tabelas abaixo. Siga os links até o código e o teste mais próximo. As regras do projeto estão em [AGENTS.md](../AGENTS.md). A [arquitetura](architecture.md) explica os limites de cada camada e o [grafo JSON](ai-graph.json) identifica os pacotes relacionados.

## Por onde começar

1. Identifique o cliente e a ação. Registre o que acontece e o resultado esperado.
2. Se a ação modifica o projeto, procure o identificador em [commands.rs](../crates/engine/src/commands.rs) e siga o registro até a implementação. O ponto de entrada é [Session::execute](../crates/engine/src/lib.rs).
3. Consulte `depends_on` para descer até a implementação e `used_by` para encontrar consumidores que podem precisar de testes. Confirme a função chamada no código.
4. Reproduza o problema. Ao editar o projeto, verifique também desfazer, refazer e reabrir. Para uma mudança visual, confira foco, teclado e a árvore de acessibilidade.

| Cliente | Entrada | Onde continuar |
|---|---|---|
| Aplicativo Windows, macOS e Linux | [filmcraft](../apps/filmcraft/src/main.rs) | [Aplicação egui](../crates/ui-egui/src/app.rs) e [ciclo de cada quadro](../crates/ui-egui/src/app/frame.rs) |
| Navegador | [filmcraft-web](../apps/filmcraft-web/src/lib.rs) | [Página](../apps/filmcraft-web/web/index.html) e [diferenças entre web e desktop](web.md) |
| Terminal e MCP | [filmcraft-cli](../apps/filmcraft-cli/src/main.rs) | [Servidor](../crates/automation/src/server.rs), [ponte](../crates/automation/src/bridge.rs) e [guia de automação](agents.md) |
| Comandos da janela aberta | [Servidor de controle](../apps/filmcraft/src/control_server.rs) | [Entrada na interface](../crates/ui-egui/src/control.rs) e [protocolo](control-protocol.md) |

## Mapa das telas

Os nomes em inglês ajudam a localizar os componentes no código. O desenho mostra as áreas da interface e exemplos de painéis em cada área.

```mermaid
flowchart TD
    H["Barra superior"] --> I["Início · Home"]
    H --> M["Importar · Import"]
    H --> E["Editar · Edit"]
    H --> X["Exportar · Export"]
    I --> R["Projetos recentes"]
    M --> B["Navegador de mídia"]
    E --> W["Espaços de trabalho"]
    W --> T["Timeline e monitores"]
    W --> P["Texto, áudio e efeitos"]
    X --> Q["Prévia, ajustes e fila"]
```

A [barra superior](../crates/ui-egui/src/header.rs) escolhe o modo. Em [dock.rs](../crates/ui-egui/src/dock.rs), procure `PanelKind` para localizar um painel, `WORKSPACES` e `builtin_set` para os espaços de trabalho. Um layout personalizado salvo em `workspaces.json` pode diferir do padrão.

### Interface, importação e edição

| Tarefa | Arquivos para investigar | Teste de referência |
|---|---|---|
| Início, novo projeto e recentes | [Home](../crates/ui-egui/src/panels/home.rs), [novo projeto](../crates/ui-egui/src/panels/new_project.rs), [recentes](../crates/engine/src/recent_projects.rs) | [home_ui](../crates/ui-egui/tests/it/home_ui.rs) |
| Importar, mídia offline e reconexão | [Importar](../crates/ui-egui/src/panels/import_mode.rs), [file.import](../crates/ui-egui/src/app/files.rs), [fontes](../crates/engine/src/media_pool.rs), [reconexão](../crates/engine/src/relink.rs) | [relink_tests](../crates/engine/src/relink_tests.rs) |
| Fontes, ícones, escala e espaçamento | [Aparência](../crates/ui-egui/src/appearance.rs), [medidas](../crates/ui-egui/src/sizes.json), [cabeçalho](../crates/ui-egui/src/header.rs) | [interface_zoom_ui](../crates/ui-egui/tests/it/interface_zoom_ui.rs) |
| Painéis, abas e divisórias | [Dock](../crates/ui-egui/src/dock.rs), [interações](../crates/ui-egui/src/dock_ui.rs), [espaços de trabalho](../crates/ui-egui/src/panels/workspaces.rs) | [workspaces_ui](../crates/ui-egui/tests/it/workspaces_ui.rs) |
| Menus e atalhos | [Menus](../crates/ui-egui/src/menus.rs), [teclas](../crates/ui-egui/src/app/keys.rs), [atalhos registrados](../crates/engine/src/shortcuts.rs), [referência](keyboard.md) | [keyboard_ui](../crates/ui-egui/tests/it/keyboard_ui.rs) |
| Tradução em português | [Seleção de idioma](../crates/ui-egui/src/i18n.rs), [catálogo pt-BR](../crates/ui-egui/src/i18n/pt-br.tsv), [localização](localization-parity.md) | [Testes do catálogo](../crates/ui-egui/src/i18n.rs) |
| Timeline, zoom, régua e Ajustar | [Painel](../crates/ui-egui/src/panels/timeline.rs), [fit_tracks](../crates/ui-egui/src/panels/timeline/toolbar.rs), [vista por sequência](../crates/ui-egui/src/app/prefs.rs) | [timeline_scroll_ui](../crates/ui-egui/tests/it/timeline_scroll_ui.rs) |
| Miniaturas, nome do clipe e forma de onda | [Clipes](../crates/ui-egui/src/panels/timeline/clips.rs), [picos de áudio](../crates/ui-egui/src/panels/timeline/waveforms.rs), [tempo da fonte](../crates/project/src/track.rs) | [timeline_show_names_ui](../crates/ui-egui/tests/it/timeline_show_names_ui.rs) e testes em `waveforms.rs` |
| Corte, arraste, trim e ripple | [Gestos](../crates/ui-egui/src/panels/timeline/edits.rs), [trim](../crates/engine/src/trim.rs), [operações de edição](../crates/edit/src/lib.rs) | [timeline_trim_ui](../crates/ui-egui/tests/it/timeline_trim_ui.rs) e [trim_tests](../crates/engine/src/trim_tests.rs) |
| Monitores, reprodução e sincronismo | [Monitor](../crates/ui-egui/src/panels/monitor.rs), [relógio](../crates/ui-egui/src/app/playback.rs), [quadros](../crates/ui-egui/src/frames.rs), [composição](../crates/render/src/lib.rs) | [playback_clock_ui](../crates/ui-egui/tests/it/playback_clock_ui.rs) |
| Mixer, volume e medidores | [Mixer](../crates/ui-egui/src/panels/mixer.rs), [comandos](../crates/engine/src/mixer.rs), [mixagem](../crates/render/src/mixer.rs), [áudio](../crates/render/src/audio.rs), [Claude Podcast](../crates/engine/src/podcast.rs) | [mixer_tests](../crates/engine/src/mixer_tests.rs) |
| Efeitos, cor e GPU | [Controles](../crates/ui-egui/src/panels/effect_controls.rs), [cor](../crates/ui-egui/src/panels/lumetri.rs), [efeitos](../crates/render/src/effects.rs), [Claude Effects](../crates/engine/src/looks.rs), [Claude Transitions](../crates/engine/src/transition_templates.rs), [GPU](../crates/gpu/src/lib.rs) | [color_tests](../crates/engine/src/color_tests.rs) e [comparações de imagem](../crates/golden/) |

### Texto, exportação e recuperação

| Tarefa | Arquivos para investigar | Teste de referência |
|---|---|---|
| Whisper, idioma e origem da fala | [Painel Texto](../crates/ui-egui/src/panels/text/transcript.rs), [diálogo](../crates/ui-egui/src/panels/menu_dialogs.rs), [seleção de faixas](../crates/engine/src/sequence_extras.rs), [transcrição](../crates/engine/src/transcript.rs) | [transcript_tests](../crates/engine/src/transcript_tests.rs) e [tarefa em segundo plano](../crates/ui-egui/tests/it/transcribe_background_ui.rs) |
| Download e cache de modelos | [Aviso de download](../crates/ui-egui/src/panels/speech_model.rs), [modelos](../crates/engine/src/speech_models.rs), [cache de transcrições](../crates/engine/src/transcript_cache.rs) | [speech_model_ui](../crates/ui-egui/tests/it/speech_model_ui.rs) |
| Legendas, SRT e VTT | [Painel](../crates/ui-egui/src/panels/text/captions.rs), [estilos](../crates/ui-egui/src/panels/caption_styles.rs), [modelos](../crates/captions/src/templates.rs), [comandos](../crates/engine/src/captions.rs), [formatos](../crates/captions/src/lib.rs), [arquivo junto do vídeo](../crates/engine/src/export_tools.rs) | [caption_export_ui](../crates/ui-egui/tests/it/caption_export_ui.rs) e [export_tests](../crates/engine/src/export_tests.rs) |
| Exportar, nome, prévia e fila | [Parâmetros](../crates/ui-egui/src/panels/export_mode.rs), [prévia](../crates/ui-egui/src/panels/export_mode/preview.rs), [fila](../crates/ui-egui/src/panels/export_mode/queue.rs), [exportação rápida](../crates/ui-egui/src/panels/export_mode/quick.rs) | [export_ui](../crates/ui-egui/tests/it/export_ui.rs) |
| Codificação, cancelamento e arquivo final | [Tarefas](../crates/engine/src/export_tools.rs), [exportação](../crates/export/src/run.rs), [codificação](../crates/export/src/job.rs), [saída](../crates/export/src/output.rs), [substituição dos arquivos](../crates/engine/src/export_tools/staging.rs) | [export_tests](../crates/engine/src/export_tests.rs) e testes em `staging.rs` |
| Decodificação e aceleração no Windows | [Codecs](../crates/codecs/src/lib.rs), [Media Foundation](../crates/platform/src/media_foundation.rs), [encoder de hardware](../crates/platform/src/hardware_encode.rs) | [Roteamento da exportação](../crates/engine/src/export_routing_tests.rs) |
| Abrir, salvar, desfazer e reabrir | [Comandos de arquivo](../crates/engine/src/commands.rs), [modelo](../crates/project/src/lib.rs), [serialização](../crates/format/src/lib.rs), [escrita atômica](../crates/format/src/atomic.rs) | [file_tests](../crates/engine/src/file_tests.rs) e [histórico](../crates/engine/src/history_tests.rs) |
| Salvamento automático e recuperação | [Pasta do projeto](../crates/engine/src/project_tools.rs), [worker](../crates/engine/src/autosave.rs), [retenção](../crates/format/src/autosave.rs), [recuperação](../crates/ui-egui/src/panels/recovery.rs) | [autosave_tests](../crates/engine/src/autosave_tests.rs) |

## Três caminhos para diagnosticar

- **Whisper transcreveu o clipe errado.** Compare `sequence.transcribe` e `transcript.generate`. O primeiro prepara os itens em `transcribe_params`. O segundo pode usar a seleção do painel Projeto. Confira `options` para o idioma e [sequence_words](../crates/edit/src/transcript.rs) para as sobreposições. Os modelos vêm de `craft-asr`, uma dependência externa. Consulte [transcrições](transcripts.md).
- **Exportação sem legenda.** Identifique `file.exportMedia`, `export.quick` ou `export.queue.add`. No último caso, siga `pump_queue`. Os caminhos chegam a `spawn_export`. Para um SRT separado, procure `write_sidecar`. Para texto incorporado, compare a prévia com [pipeline.rs](../crates/export/src/pipeline.rs). Para falhas na substituição de arquivos, confira [as condições de uso da pasta temporária](../crates/export/README.md).
- **Backup ausente.** Compare `file.autoSaveStatus` e `file.listAutoSaves` com `project_auto_save_dir`. Siga a gravação periódica em `auto_save` e a cópia antes de trocar de projeto em `snapshot_dirty`. A recuperação após falha usa outro mecanismo. Consulte [arquivos de projeto](project-files.md).

## Grafo de dependências

Cada seta abaixo significa “depende diretamente de”. Esta seleção resume os caminhos mais comuns. O [grafo completo](ai-graph.json) inclui todos os pacotes internos do aplicativo e as relações inversas.

```mermaid
flowchart TD
    D["filmcraft"] --> UI["ui-egui"]
    W["filmcraft-web"] --> UI
    C["filmcraft-cli"] --> A["automation"]
    UI --> E["engine"]
    A --> E
    E --> X["export"]
    E --> F["format"]
    E --> M["edit"]
    E --> R["render"]
    X --> R
    F --> P["project"]
    M --> P
    R --> P
```

O índice usa o nome completo do pacote, por exemplo `filmcraft-export`. Cada registro traz `entry`, `manifest`, `layer`, `depends_on` e `used_by`. Os caminhos partem da raiz do repositório. Para seguir o impacto indireto, percorra `used_by` de cada consumidor sem repetir os pacotes visitados.

As relações vêm dos manifestos do Cargo e incluem dependências normais e de compilação de todas as plataformas e funcionalidades opcionais. A lista exclui `xtask`, dependências externas e dependências de desenvolvimento. Um pacote sem consumidores pode ter testes que o usam. A presença de uma ligação no grafo não garante que aquele código rode no Windows ou que uma função específica seja chamada.

### Consulta rápida no PowerShell

Na raiz do repositório, consulte quem depende da exportação e veja o arquivo de entrada do motor.

```powershell
$grafo = Get-Content -Raw -Encoding UTF8 .\docs\ai-graph.json | ConvertFrom-Json
$grafo.packages.'filmcraft-export'.used_by
$grafo.packages.'filmcraft-engine'.entry
```

### Verificação e manutenção

- Ao mover telas, comandos ou testes, ajuste os links e exemplos neste mapa.
- Quando mudar um pacote, uma dependência interna, a entrada de um pacote ou sua camada, execute `cargo xtask ai-graph` e revise a diferença no JSON.
- Execute `cargo xtask ai-graph --check` para comparar o JSON com os metadados atuais e verificar os caminhos dos links locais deste mapa. A verificação não interpreta a descrição das funções nem valida âncoras.
- Use `cargo xtask layers` para validar as regras entre camadas. Escolha os testes pelo [guia de testes](testing.md). Para a fila, por exemplo, comece por `cargo test -p filmcraft-engine export_tests` e `cargo test -p filmcraft-ui-egui --test it export_ui`.

Para escolher prioridades, consulte o [roteiro](../ROADMAP.md) e as [lacunas conhecidas](gaps.md). Para operar o aplicativo por comandos, consulte o [protocolo de controle](control-protocol.md).
