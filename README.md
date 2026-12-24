# Claude Tokens Usage

Painel local do consumo de tokens do Claude Code: custo ao preço da API, horários de trabalho, custo por hora e por projeto. Lê `~/.claude/projects/**/*.jsonl` e nada sai do computador.

Há duas formas de o usar, com a mesma página (`tokens-claude.html`):

- **App Windows (exe):** lê a pasta sozinha ao abrir e volta a verificar a cada minuto. Funciona sem internet.
- **Página no browser:** abre `tokens-claude.html` no Chrome ou Edge e escolhe a pasta `C:\Users\<utilizador>\.claude\projects`.

O Claude Code apaga os transcripts antigos. A app e a página guardam o resumo de cada ficheiro já lido, por isso o histórico mantém-se a partir da primeira leitura.

## Compilar a app

Precisa de Node, Rust (`x86_64-pc-windows-msvc`) e das C++ Build Tools do Visual Studio.

```powershell
npm install
npm run build
```

Resultado em `src-tauri/target/release/`:

- `claude-tokens-usage.exe`: portátil, corre sem instalar.
- `bundle/nsis/Claude Tokens Usage_<versão>_x64-setup.exe`: instalador, por utilizador, com atalho no menu Iniciar.

`npm run dev` abre a app em modo de desenvolvimento. `cargo test` em `src-tauri` corre os testes.

## Como está feito

- `tokens-claude.html`: toda a interface e os cálculos. É o único sítio a editar.
- `scripts/build-ui.mjs`: gera `build/ui` a partir da página, com o Tailwind compilado e as letras incluídas.
- `src-tauri/`: janela Tauri. `src/transcripts.rs` só lê ficheiros `.jsonl` dentro da pasta dos transcripts e passa à página apenas os campos de uso, sem o texto das conversas. Respeita `CLAUDE_CONFIG_DIR`.

Os preços por modelo estão na constante `PRICES` da página. Um modelo que não esteja lá aparece em "Preços usados" como sem preço e não entra no custo.
