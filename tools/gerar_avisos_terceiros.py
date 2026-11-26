"""Gera THIRD-PARTY-NOTICES.txt com as licenças das bibliotecas incluídas no executável.

Lê o grafo de dependências pelo `cargo metadata` (apenas dependências normais,
ou seja, as que entram no .exe para Windows x64) e copia os arquivos de licença
de cada pacote a partir do cache local do Cargo. Textos idênticos são agrupados.

Uso: python tools/gerar_avisos_terceiros.py
Rode novamente sempre que mudar as dependências no Cargo.toml.
"""
import json
import re
import subprocess
from collections import OrderedDict
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent
ALVO = "x86_64-pc-windows-msvc"
PADRAO_LICENCA = re.compile(r"^(LICEN[CS]E|COPYING|COPYRIGHT|NOTICE|UNLICENSE)", re.I)
# Em subpastas (ex.: fontes embutidas), aceita também OFL/UFL e arquivos "*license*".
PADRAO_SUBPASTA = re.compile(r"(licen[cs]e|^OFL|^UFL|^Hack-Regular\.txt$)", re.I)

# Pacotes publicados sem arquivo de licença: aviso de copyright do repositório de origem.
EGUI_MIT = """Copyright (c) 2018-2021 Emil Ernerfeldt <emil.ernerfeldt@gmail.com>

Licenciado sob MIT OR Apache-2.0 (os textos completos dessas licenças estão
reproduzidos neste documento). Fonte: https://github.com/emilk/egui"""
COMPLEMENTOS = {n: EGUI_MIT for n in (
    "ecolor", "eframe", "egui", "egui-wgpu", "egui-winit", "egui_glow", "emath",
    "epaint", "epaint_default_fonts",
)}


def metadata():
    saida = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--filter-platform", ALVO],
        cwd=RAIZ, check=True, capture_output=True, text=True, encoding="utf-8",
    ).stdout
    return json.loads(saida)


def pacotes_distribuidos(meta):
    """Pacotes alcançáveis a partir da raiz apenas por dependências normais."""
    nos = {n["id"]: n for n in meta["resolve"]["nodes"]}
    raiz = meta["resolve"]["root"]
    vistos, pilha = set(), [raiz]
    while pilha:
        atual = pilha.pop()
        if atual in vistos:
            continue
        vistos.add(atual)
        for dep in nos[atual]["deps"]:
            if any(k["kind"] is None for k in dep["dep_kinds"]):
                pilha.append(dep["pkg"])
    vistos.discard(raiz)
    pkgs = {p["id"]: p for p in meta["packages"]}
    return sorted((pkgs[i] for i in vistos), key=lambda p: (p["name"].lower(), p["version"]))


def textos_licenca(pkg):
    pasta = Path(pkg["manifest_path"]).parent
    arquivos = []
    if pkg.get("license_file"):
        arquivos.append(pasta / pkg["license_file"])
    arquivos += sorted(f for f in pasta.iterdir() if f.is_file() and PADRAO_LICENCA.match(f.name))
    if not arquivos:
        for sub in sorted(d for d in pasta.iterdir() if d.is_dir() and d.name not in ("src", "tests", "target")):
            arquivos += sorted(f for f in sub.rglob("*") if f.is_file() and PADRAO_SUBPASTA.search(f.name))
    textos, vistos = [], set()
    for f in arquivos:
        if f.resolve() in vistos or not f.exists():
            continue
        vistos.add(f.resolve())
        texto = f.read_text(encoding="utf-8", errors="replace").strip().replace("\r\n", "\n")
        if texto:
            textos.append((f.relative_to(pasta).as_posix(), texto))
    if pkg["name"] in COMPLEMENTOS:
        textos.insert(0, ("aviso de copyright", COMPLEMENTOS[pkg["name"]]))
    return textos


def main():
    meta = metadata()
    pacotes = pacotes_distribuidos(meta)
    grupos = OrderedDict()  # texto -> lista de "nome versão"
    sem_texto = []
    linhas_resumo = []
    for p in pacotes:
        ident = f"{p['name']} {p['version']}"
        lic = p.get("license") or "(ver arquivo de licença)"
        linhas_resumo.append(f"  {ident:<45} {lic}")
        textos = textos_licenca(p)
        if not textos:
            sem_texto.append(f"{ident} ({lic})")
        for nome, texto in textos:
            grupos.setdefault(texto, []).append(f"{ident} [{nome}]")

    sep = "=" * 80
    partes = [
        "AVISOS DE TERCEIROS / THIRD-PARTY NOTICES",
        "",
        "Calculadora de Hash (rHash) inclui as bibliotecas de código aberto listadas",
        "abaixo, distribuídas sob as licenças de seus respectivos autores. Os textos",
        "das licenças são reproduzidos a seguir, conforme exigido por elas.",
        "",
        f"Componentes incluídos ({len(pacotes)}):",
        "",
        *linhas_resumo,
    ]
    if sem_texto:
        partes += [
            "",
            "Pacotes sem arquivo de licença próprio (aplica-se o texto padrão da",
            "licença indicada, reproduzido em outro pacote deste documento):",
            *(f"  {s}" for s in sem_texto),
        ]
    for texto, donos in grupos.items():
        partes += ["", sep, "Aplica-se a:", *(f"  {d}" for d in donos), sep, "", texto]
    destino = RAIZ / "THIRD-PARTY-NOTICES.txt"
    destino.write_text("\n".join(partes) + "\n", encoding="utf-8")
    print(f"Gerado: {destino} ({len(pacotes)} pacotes, {len(grupos)} textos distintos, "
          f"{destino.stat().st_size // 1024} KB)")


if __name__ == "__main__":
    main()
