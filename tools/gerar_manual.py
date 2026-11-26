"""Gera docs/Manual de Uso.pdf (Calculadora de Hash / rHash).

Pré-requisitos: Python 3 com reportlab e matplotlib (usado apenas para localizar a
fonte livre DejaVu, que é embutida no PDF).

Uso (na raiz do projeto):
    powershell -ExecutionPolicy Bypass -File tools\\capturar_telas.ps1   # se a interface mudou
    python tools/gerar_manual.py

A versão do programa é lida do Cargo.toml. As capturas de tela ficam em docs/manual/img.
"""
import datetime
import os
import re
from pathlib import Path

from reportlab.lib import colors
from reportlab.lib.enums import TA_CENTER, TA_JUSTIFY
from reportlab.lib.pagesizes import A4
from reportlab.lib.styles import ParagraphStyle
from reportlab.lib.units import cm
from reportlab.pdfbase import pdfmetrics
from reportlab.pdfbase.ttfonts import TTFont
from reportlab.platypus import (
    BaseDocTemplate, CondPageBreak, Frame, Image, KeepTogether, NextPageTemplate,
    PageBreak, PageTemplate, Paragraph, Preformatted, Spacer, Table, TableStyle,
)
from reportlab.platypus.tableofcontents import TableOfContents

RAIZ = Path(__file__).resolve().parent.parent
IMG = RAIZ / "docs" / "manual" / "img"
SAIDA = RAIZ / "docs" / "Manual de Uso.pdf"
ICONE = RAIZ / "assets" / "rhash.ico"

AUTOR = "Leonidio Alves de Moraes Junior"
APP = "Calculadora de Hash (rHash)"
AZUL = colors.HexColor("#2563CD")
AZUL_CLARO = colors.HexColor("#E4EEFC")
CINZA = colors.HexColor("#555555")
MESES = ["janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho",
         "agosto", "setembro", "outubro", "novembro", "dezembro"]


def versao():
    txt = (RAIZ / "Cargo.toml").read_text(encoding="utf-8")
    return re.search(r'^version\s*=\s*"([^"]+)"', txt, re.M).group(1)


VERSAO = versao()
HOJE = datetime.date.today()
DATA_EXT = f"{MESES[HOJE.month - 1]} de {HOJE.year}"


# --- fontes -------------------------------------------------------------------
def registrar_fontes():
    import matplotlib
    d = Path(matplotlib.__file__).parent / "mpl-data" / "fonts" / "ttf"
    for nome, arq in [("Sans", "DejaVuSans.ttf"), ("Sans-B", "DejaVuSans-Bold.ttf"),
                      ("Sans-I", "DejaVuSans-Oblique.ttf"), ("Sans-BI", "DejaVuSans-BoldOblique.ttf"),
                      ("Mono", "DejaVuSansMono.ttf"), ("Mono-B", "DejaVuSansMono-Bold.ttf")]:
        pdfmetrics.registerFont(TTFont(nome, str(d / arq)))
    pdfmetrics.registerFontFamily("Sans", normal="Sans", bold="Sans-B", italic="Sans-I", boldItalic="Sans-BI")
    pdfmetrics.registerFontFamily("Mono", normal="Mono", bold="Mono-B", italic="Mono", boldItalic="Mono-B")


registrar_fontes()

# --- estilos ------------------------------------------------------------------
S = {
    "corpo": ParagraphStyle("corpo", fontName="Sans", fontSize=9.6, leading=14, alignment=TA_JUSTIFY,
                            spaceAfter=6),
    "lista": ParagraphStyle("lista", fontName="Sans", fontSize=9.6, leading=13.5, leftIndent=14,
                            bulletIndent=4, spaceAfter=3, alignment=TA_JUSTIFY),
    "h1": ParagraphStyle("h1", fontName="Sans-B", fontSize=16, leading=20, textColor=AZUL,
                         spaceBefore=4, spaceAfter=10),
    "h2": ParagraphStyle("h2", fontName="Sans-B", fontSize=12, leading=16, textColor=AZUL,
                         spaceBefore=10, spaceAfter=5),
    "h3": ParagraphStyle("h3", fontName="Sans-B", fontSize=10.2, leading=14, spaceBefore=7, spaceAfter=3),
    "legenda": ParagraphStyle("legenda", fontName="Sans-I", fontSize=8.3, leading=11, textColor=CINZA,
                              alignment=TA_CENTER, spaceBefore=3, spaceAfter=10),
    "cel": ParagraphStyle("cel", fontName="Sans", fontSize=8.4, leading=11),
    "celb": ParagraphStyle("celb", fontName="Sans-B", fontSize=8.4, leading=11, textColor=colors.white),
    "codigo": ParagraphStyle("codigo", fontName="Mono", fontSize=8.2, leading=11),
    "nota": ParagraphStyle("nota", fontName="Sans", fontSize=9, leading=13, alignment=TA_JUSTIFY),
    "ref": ParagraphStyle("ref", fontName="Sans", fontSize=8.8, leading=12.5, leftIndent=22,
                          firstLineIndent=-22, spaceAfter=4),
    "toc1": ParagraphStyle("toc1", fontName="Sans-B", fontSize=10, leading=15, leftIndent=0),
    "toc2": ParagraphStyle("toc2", fontName="Sans", fontSize=9.2, leading=13, leftIndent=16),
}

LARG = A4[0] - 4.4 * cm  # largura útil

# --- helpers de conteúdo ------------------------------------------------------
story = []


def p(t, st="corpo"):
    story.append(Paragraph(t, S[st]))


def h1(t):
    story.append(CondPageBreak(6 * cm))
    story.append(Paragraph(t, S["h1"]))


def h2(t):
    story.append(CondPageBreak(3.5 * cm))
    story.append(Paragraph(t, S["h2"]))


def h3(t):
    story.append(CondPageBreak(2.5 * cm))
    story.append(Paragraph(t, S["h3"]))


def itens(lst, num=False):
    for i, t in enumerate(lst, 1):
        story.append(Paragraph(t, S["lista"], bulletText=f"{i}." if num else "•"))
    story.append(Spacer(1, 4))


def codigo(t):
    tb = Table([[Preformatted(t, S["codigo"])]], colWidths=[LARG])
    tb.setStyle(TableStyle([
        ("BACKGROUND", (0, 0), (-1, -1), colors.HexColor("#F3F4F6")),
        ("BOX", (0, 0), (-1, -1), 0.5, colors.HexColor("#D0D4DA")),
        ("LEFTPADDING", (0, 0), (-1, -1), 8), ("RIGHTPADDING", (0, 0), (-1, -1), 8),
        ("TOPPADDING", (0, 0), (-1, -1), 6), ("BOTTOMPADDING", (0, 0), (-1, -1), 6),
    ]))
    story.append(tb)
    story.append(Spacer(1, 8))


def nota(titulo, t, cor="#2563CD", fundo="#EEF4FD"):
    tb = Table([[Paragraph(f'<font name="Sans-B" color="{cor}">{titulo}</font> {t}', S["nota"])]],
               colWidths=[LARG])
    tb.setStyle(TableStyle([
        ("BACKGROUND", (0, 0), (-1, -1), colors.HexColor(fundo)),
        ("LINEBEFORE", (0, 0), (0, -1), 3, colors.HexColor(cor)),
        ("LEFTPADDING", (0, 0), (-1, -1), 9), ("RIGHTPADDING", (0, 0), (-1, -1), 8),
        ("TOPPADDING", (0, 0), (-1, -1), 6), ("BOTTOMPADDING", (0, 0), (-1, -1), 6),
    ]))
    story.append(tb)
    story.append(Spacer(1, 8))


def atencao(t):
    nota("Atenção:", t, "#B42318", "#FDECEC")


def tabela(cab, linhas, larguras):
    dados = [[Paragraph(c, S["celb"]) for c in cab]]
    dados += [[Paragraph(c, S["cel"]) for c in ln] for ln in linhas]
    tb = Table(dados, colWidths=[w * LARG for w in larguras], repeatRows=1)
    tb.setStyle(TableStyle([
        ("BACKGROUND", (0, 0), (-1, 0), AZUL),
        ("ROWBACKGROUNDS", (0, 1), (-1, -1), [colors.white, colors.HexColor("#F5F7FA")]),
        ("GRID", (0, 0), (-1, -1), 0.4, colors.HexColor("#C9CED6")),
        ("VALIGN", (0, 0), (-1, -1), "TOP"),
        ("LEFTPADDING", (0, 0), (-1, -1), 5), ("RIGHTPADDING", (0, 0), (-1, -1), 5),
        ("TOPPADDING", (0, 0), (-1, -1), 3.5), ("BOTTOMPADDING", (0, 0), (-1, -1), 3.5),
    ]))
    story.append(tb)
    story.append(Spacer(1, 10))


n_fig = [0]


def figura(arquivo, legenda, largura=1.0):
    caminho = IMG / arquivo
    if not caminho.exists():
        p(f"<i>[Figura ausente: {arquivo} — execute tools\\capturar_telas.ps1]</i>")
        return
    from PIL import Image as PILImage
    w, h = PILImage.open(caminho).size
    lw = LARG * largura
    img = Image(str(caminho), width=lw, height=lw * h / w)
    img.hAlign = "CENTER"
    moldura = Table([[img]], colWidths=[lw + 2])
    moldura.setStyle(TableStyle([("BOX", (0, 0), (-1, -1), 0.6, colors.HexColor("#B8C0CC")),
                                 ("LEFTPADDING", (0, 0), (-1, -1), 0), ("RIGHTPADDING", (0, 0), (-1, -1), 0),
                                 ("TOPPADDING", (0, 0), (-1, -1), 0), ("BOTTOMPADDING", (0, 0), (-1, -1), 0)]))
    n_fig[0] += 1
    story.append(KeepTogether([moldura, Paragraph(f"Figura {n_fig[0]} — {legenda}", S["legenda"])]))


# --- documento: modelo de páginas ----------------------------------------------
class Doc(BaseDocTemplate):
    def __init__(self, arq):
        super().__init__(str(arq), pagesize=A4, leftMargin=2.2 * cm, rightMargin=2.2 * cm,
                         topMargin=2.3 * cm, bottomMargin=2.0 * cm,
                         title=f"{APP} — Manual de Uso", author=AUTOR,
                         subject=f"Manual de Uso, versão {VERSAO}",
                         keywords="hash, SHA-256, SHA-512, integridade, cadeia de custódia",
                         creator="tools/gerar_manual.py")
        fr = Frame(self.leftMargin, self.bottomMargin, self.width, self.height, id="f")
        self.addPageTemplates([PageTemplate("capa", [fr], onPage=self.capa),
                               PageTemplate("normal", [fr], onPage=self.cabecalho)])

    def afterFlowable(self, fl):
        if isinstance(fl, Paragraph) and fl.style.name in ("h1", "h2"):
            nivel = 0 if fl.style.name == "h1" else 1
            texto = fl.getPlainText()
            chave = f"h{id(fl)}"
            self.canv.bookmarkPage(chave)
            self.canv.addOutlineEntry(texto, chave, level=nivel, closed=nivel > 0)
            self.notify("TOCEntry", (nivel, texto, self.page, chave))

    @staticmethod
    def capa(c, d):
        c.saveState()
        c.setFillColor(AZUL)
        c.rect(0, A4[1] - 9.5 * cm, A4[0], 9.5 * cm, stroke=0, fill=1)
        if ICONE.exists():
            from PIL import Image as PILImage
            ico = PILImage.open(ICONE)
            ico.size = (256, 256)
            tmp = RAIZ / "target" / "_icone_manual.png"
            tmp.parent.mkdir(exist_ok=True)
            ico.save(tmp)
            c.drawImage(str(tmp), 2.2 * cm, A4[1] - 7.4 * cm, 4 * cm, 4 * cm, mask="auto")
        c.setFillColor(colors.white)
        c.setFont("Sans-B", 30)
        c.drawString(7.2 * cm, A4[1] - 4.6 * cm, "Calculadora de Hash")
        c.setFont("Sans", 16)
        c.drawString(7.2 * cm, A4[1] - 5.6 * cm, "rHash — Manual de Uso")
        c.setFont("Sans", 11)
        c.drawString(7.2 * cm, A4[1] - 6.6 * cm, f"Versão do software: {VERSAO}")
        c.setFillColor(colors.black)
        c.setFont("Sans", 11)
        y = A4[1] - 12 * cm
        for linha in ["Cálculo, comparação e registro de hashes criptográficos",
                      "(MD5, SHA-1, SHA-256 e SHA-512) com processamento paralelo",
                      "para Microsoft Windows."]:
            c.drawString(2.2 * cm, y, linha)
            y -= 0.6 * cm
        c.setFont("Sans-B", 11)
        c.drawString(2.2 * cm, 5.2 * cm, "Autor")
        c.setFont("Sans", 10.5)
        c.drawString(2.2 * cm, 4.6 * cm, AUTOR)
        c.drawString(2.2 * cm, 3.6 * cm, DATA_EXT.capitalize())
        c.setFillColor(CINZA)
        c.setFont("Sans", 8.5)
        c.drawString(2.2 * cm, 2.4 * cm, f"Copyright © {HOJE.year} {AUTOR}. Distribuído sob a Licença MIT.")
        c.restoreState()

    @staticmethod
    def cabecalho(c, d):
        c.saveState()
        c.setStrokeColor(colors.HexColor("#C9CED6"))
        c.setLineWidth(0.5)
        c.line(2.2 * cm, A4[1] - 1.6 * cm, A4[0] - 2.2 * cm, A4[1] - 1.6 * cm)
        c.line(2.2 * cm, 1.4 * cm, A4[0] - 2.2 * cm, 1.4 * cm)
        c.setFont("Sans", 8)
        c.setFillColor(CINZA)
        c.drawString(2.2 * cm, A4[1] - 1.4 * cm, f"{APP} — Manual de Uso")
        c.drawRightString(A4[0] - 2.2 * cm, A4[1] - 1.4 * cm, f"Versão {VERSAO}")
        c.drawString(2.2 * cm, 1.0 * cm, f"© {HOJE.year} {AUTOR} · Licença MIT")
        c.drawRightString(A4[0] - 2.2 * cm, 1.0 * cm, f"Página {d.page}")
        c.restoreState()


# =============================================================================
# CONTEÚDO
# =============================================================================
story.append(NextPageTemplate("normal"))
story.append(PageBreak())

# --- controle do documento e sumário ---------------------------------------------
p("Controle do documento", "h3")
tabela(["Item", "Descrição"], [
    ["Documento", "Manual de Uso"],
    ["Software", f"{APP}, versão {VERSAO}, executável <font name='Mono'>calculadora-hash.exe</font>"],
    ["Plataforma", "Microsoft Windows 10 ou 11, 64 bits (x64 ou Arm com emulação x64)"],
    ["Autor", AUTOR],
    ["Data", HOJE.strftime("%d/%m/%Y")],
    ["Licença", "MIT — uso, cópia, modificação e redistribuição livres; fornecido “como está”, sem garantia"],
], [0.22, 0.78])

story.append(Paragraph("Sumário", S["h3"]))
toc = TableOfContents()
toc.levelStyles = [S["toc1"], S["toc2"]]
toc.dotsMinLevel = 0
story.append(toc)
story.append(PageBreak())

# --- 1. Introdução -------------------------------------------------------------
h1("1. Introdução")
h2("1.1 Finalidade")
p("A <b>Calculadora de Hash (rHash)</b> calcula o <i>resumo criptográfico</i> (hash) de um ou mais arquivos, "
  "registra o resultado em um arquivo de texto ao lado de cada arquivo, compara os resumos entre si e emite um "
  "relatório em PDF. Seu objetivo principal é <b>acelerar o cálculo do SHA-256</b> de aplicações, instaladores, "
  "documentos e demais arquivos, processando vários deles em paralelo, de forma que a verificação de "
  "integridade possa ser feita de modo rápido, padronizado e documentado.")
p("Os algoritmos MD5, SHA-1 e SHA-512 também estão disponíveis, principalmente para compatibilidade com "
  "registros antigos e com ferramentas de terceiros (veja a seção 2.2 sobre as limitações de cada um).")
h2("1.2 Público-alvo")
p("Usuários que precisam conferir se um arquivo é idêntico a uma referência — por exemplo, ao receber um "
  "instalador, ao transferir arquivos entre mídias, ao arquivar documentos ou ao preservar material digital "
  "que possa vir a ser utilizado como prova. Não é necessário conhecimento de programação; as seções 2 e 7 "
  "apresentam os conceitos técnicos e as boas práticas com as respectivas referências normativas.")
h2("1.3 Convenções deste manual")
itens([
    "Nomes de botões e campos da interface aparecem em <b>negrito</b> (ex.: <b>Calcular hash</b>).",
    "Nomes de arquivos, comandos e valores aparecem em <font name='Mono'>fonte monoespaçada</font>.",
    "Números entre colchetes, como [1], remetem à lista de <b>Referências técnicas</b> (seção 12).",
    "Os quadros <font color='#2563CD'><b>Nota</b></font> trazem informações complementares e os quadros "
    "<font color='#B42318'><b>Atenção</b></font>, cuidados que evitam erros ou perda de valor probatório.",
])

# --- 2. Conceitos ---------------------------------------------------------------
h1("2. Conceitos fundamentais")
h2("2.1 Função hash criptográfica")
p("Uma função hash criptográfica transforma uma sequência de bytes de qualquer tamanho em um valor de tamanho "
  "fixo, chamado <i>resumo</i> (<i>message digest</i>). Os algoritmos SHA-1, SHA-256 e SHA-512 são especificados "
  "pelo NIST na norma FIPS 180-4 [1]; o MD5 é descrito na RFC 1321 [2]. As propriedades que tornam o resumo útil "
  "para verificar integridade são [1][8]:")
itens([
    "<b>Determinismo:</b> o mesmo conteúdo produz sempre o mesmo resumo, em qualquer computador ou programa.",
    "<b>Efeito avalanche:</b> a alteração de um único bit no arquivo muda, em média, metade dos bits do resumo — "
    "o resultado é completamente diferente.",
    "<b>Resistência à pré-imagem:</b> conhecido um resumo, é computacionalmente inviável encontrar um conteúdo que o produza.",
    "<b>Resistência à segunda pré-imagem:</b> dado um arquivo, é inviável produzir outro diferente com o mesmo resumo.",
    "<b>Resistência a colisões:</b> é inviável encontrar <i>quaisquer</i> dois conteúdos diferentes com o mesmo resumo.",
])
p("O resumo depende <b>apenas do conteúdo</b> do arquivo. Nome, pasta, datas e atributos não influenciam o "
  "resultado: um arquivo renomeado ou copiado para outra mídia mantém o mesmo hash, e dois arquivos com nomes "
  "diferentes, mas conteúdo idêntico, terão resumos iguais.")

h2("2.2 Algoritmos disponíveis")
tabela(["Algoritmo", "Resumo", "Hex.", "Especificação", "Resistência a colisões [8][9]",
        "Recomendação"], [
    ["MD5", "128 bits", "32", "RFC 1321 [2]", "Quebrada — colisões práticas desde 2004/2005 [6]",
     "Apenas compatibilidade com registros legados [5]"],
    ["SHA-1", "160 bits", "40", "FIPS 180-4 [1]; RFC 3174 [3]", "Quebrada — colisão pública em 2017 [7]",
     "Apenas compatibilidade; o NIST prevê sua retirada até 2030 [10]"],
    ["SHA-256", "256 bits", "64", "FIPS 180-4 [1]; RFC 6234 [4]", "128 bits de segurança",
     "<b>Recomendado (padrão do programa)</b>"],
    ["SHA-512", "512 bits", "128", "FIPS 180-4 [1]; RFC 6234 [4]", "256 bits de segurança",
     "Recomendado; margem de segurança maior"],
], [0.135, 0.105, 0.075, 0.19, 0.235, 0.26])
p("<font size='8'>Hex.: quantidade de dígitos hexadecimais exibidos pelo programa (4 bits por dígito).</font>")
p("A <i>força de segurança</i> contra colisões de uma função hash ideal com resumo de <i>n</i> bits é de "
  "<i>n</i>/2 bits [8]. Para MD5 e SHA-1 existem ataques muito melhores que esse limite, o que significa que "
  "uma pessoa mal-intencionada pode <b>fabricar</b> dois arquivos diferentes com o mesmo resumo. Por isso, esses "
  "dois algoritmos não devem ser usados como única garantia de integridade quando houver possibilidade de "
  "adulteração deliberada [5][9].")
nota("Nota:", "colisões fabricadas exigem que o atacante prepare <i>ambos</i> os arquivos. Para detectar erros "
     "acidentais (falhas de cópia, corrupção de mídia) mesmo o MD5 continua eficaz; a recomendação de usar SHA-256 "
     "ou SHA-512 decorre do cenário em que alguém tenha interesse em adulterar o arquivo.")
p("Em processadores de 64 bits sem instruções específicas para SHA, o SHA-512 costuma ser mais rápido que o "
  "SHA-256 por byte processado, pois opera com palavras de 64 bits [1]. Em processadores com as extensões "
  "<i>Intel SHA</i> (SHA-NI), presentes em muitos modelos recentes, o SHA-256 é acelerado por hardware e tende a "
  "ser o mais rápido. Na prática, com discos comuns, o fator limitante costuma ser a velocidade de leitura (seção 8).")

h2("2.3 Integridade não é autenticidade")
p("A igualdade de resumos demonstra que um arquivo é <b>idêntico</b> ao arquivo que deu origem ao resumo de "
  "referência. Ela não informa <b>quem</b> produziu o arquivo nem se a referência é legítima: se um atacante "
  "puder substituir o arquivo <i>e</i> o resumo publicado, a verificação passará. Por isso:")
itens([
    "obtenha o resumo de referência por um canal confiável e independente do arquivo (site oficial em HTTPS, "
    "documento assinado, termo de apreensão, laudo etc.);",
    "quando autoria e integridade precisarem ser comprovadas em conjunto, utilize assinatura digital — no Brasil, "
    "certificados da ICP-Brasil, cujas assinaturas têm presunção de veracidade nos termos da MP nº 2.200-2/2001 [13].",
])

h2("2.4 Aplicações típicas")
tabela(["Aplicação", "Como o rHash ajuda"], [
    ["Verificação de instaladores e downloads",
     "Calcule o SHA-256 do arquivo baixado e compare com o valor publicado pelo fornecedor."],
    ["Cópias, backups e transferências entre mídias",
     "Calcule o hash na origem e no destino; use <b>Comparar hashes</b> para confirmar que as cópias são idênticas."],
    ["Preservação de evidência digital e cadeia de custódia",
     "Registre o resumo no momento da coleta e confira-o a cada etapa posterior (seção 7.2), conforme a "
     "ABNT NBR ISO/IEC 27037 [11] e os arts. 158-A a 158-F do Código de Processo Penal [12]."],
    ["Identificação de duplicatas",
     "Arquivos com conteúdo idêntico formam grupos coloridos na comparação, mesmo com nomes diferentes."],
    ["Monitoramento de alterações",
     "Ao recalcular, o programa compara automaticamente com o .txt salvo anteriormente e alerta divergências."],
], [0.32, 0.68])

# --- 3. Instalação --------------------------------------------------------------
h1("3. Requisitos e instalação")
h2("3.1 Requisitos")
tabela(["Item", "Requisito"], [
    ["Sistema operacional", "Windows 10 ou Windows 11, 64 bits"],
    ["Processador", "x64 (Intel/AMD) ou Windows 11 em Arm (emulação x64)"],
    ["Vídeo", "Driver gráfico com suporte a OpenGL 2.0 ou superior (presente na quase totalidade dos computadores)"],
    ["Espaço em disco", "Aproximadamente 15 MB"],
    ["Permissões", "Não exige administrador: a instalação é feita para o usuário atual"],
], [0.28, 0.72])
h2("3.2 Instalação")
p(f"Execute o instalador <font name='Mono'>CalculadoraHash-{VERSAO}-setup.exe</font> e siga o assistente:")
itens([
    "<b>Contrato de licença:</b> leia os termos da Licença MIT e selecione <i>Eu aceito o acordo</i>.",
    "<b>Local de instalação:</b> por padrão, <font name='Mono'>%LOCALAPPDATA%\\Programs\\rHash</font> "
    "(pasta de programas do usuário).",
    "<b>Tarefas adicionais:</b> a opção <i>Criar um ícone na Área de Trabalho</i> vem marcada.",
    "<b>Concluir:</b> marque <i>Executar rHash</i> para abrir o programa ao final.",
], num=True)
p("São instalados: o executável <font name='Mono'>calculadora-hash.exe</font>, este manual, "
  "<font name='Mono'>LICENSE.txt</font>, <font name='Mono'>THIRD-PARTY-NOTICES.txt</font> (licenças dos "
  "componentes de terceiros) e <font name='Mono'>README.md</font>. Um atalho é criado no menu Iniciar.")
nota("Nota:", "o Microsoft Defender SmartScreen pode exibir o aviso <i>“O Windows protegeu o computador”</i>, "
     "pois o instalador não possui assinatura de código comercial. Confira o hash do instalador (seção 3.3) e, "
     "estando correto, clique em <i>Mais informações</i> → <i>Executar assim mesmo</i>.")
h2("3.3 Verificando o próprio instalador")
p("Antes de instalar, é boa prática conferir o resumo do instalador com o valor divulgado por quem o "
  "distribuiu. No PowerShell [15]:")
codigo(f"Get-FileHash .\\CalculadoraHash-{VERSAO}-setup.exe -Algorithm SHA256")
h2("3.4 Uso sem instalação (portátil)")
p("O programa é um único executável e não grava configurações no registro do Windows. Pode ser copiado e "
  "executado diretamente de outra pasta ou de um pendrive; neste caso, mantenha junto os arquivos de licença.")
h2("3.5 Desinstalação")
p("Em <i>Configurações</i> → <i>Aplicativos</i> → <i>Aplicativos instalados</i>, localize <b>rHash</b> e "
  "escolha <i>Desinstalar</i>. Os arquivos <font name='Mono'>.txt</font> de hash e os relatórios PDF gerados "
  "permanecem nas pastas onde foram salvos.")

# --- 4. Interface ----------------------------------------------------------------
h1("4. Visão geral da interface")
figura("01-tela-inicial.png", "Tela inicial do programa, com a lista de arquivos vazia.")
p("A janela é dividida em cinco áreas:")
tabela(["Área", "Descrição"], [
    ["Faixa superior (guia rápido)", "Resume os cinco passos de uso e contém o botão <b>Sobre</b>."],
    ["Barra de ferramentas", "Botões de ação e opções de cálculo (detalhados na tabela seguinte)."],
    ["Lista de arquivos", "Uma linha por arquivo, com as colunas descritas na seção 5.4."],
    ["Painel de detalhes", "Aparece quando há arquivo selecionado; mostra metadados e o hash completo (seção 5.7)."],
    ["Barra de status", "Linha inferior com a mensagem da última operação (progresso, resultado, erros)."],
], [0.3, 0.7])
tabela(["Controle", "Função"], [
    ["<b>Adicionar arquivos</b>", "Abre o seletor do Windows para incluir um ou vários arquivos na lista."],
    ["<b>Limpar lista</b>", "Remove todos os arquivos da lista (não apaga nada do disco)."],
    ["<b>Algoritmo</b>", "Escolhe MD5, SHA-1, SHA-256 (padrão) ou SHA-512. Trocar o algoritmo descarta os resultados calculados."],
    ["<b>Salvar .txt na pasta do arquivo</b>", "Quando marcado (padrão), grava o resumo em um arquivo de texto ao lado de cada arquivo (seção 5.5)."],
    ["<b>Processos simultâneos</b>", "Quantos arquivos são lidos ao mesmo tempo, de 1 a 64 (seção 5.3)."],
    ["<b>Calcular hash</b>", "Calcula (ou recalcula) o resumo de todos os arquivos da lista."],
    ["<b>Comparar hashes</b>", "Calcula apenas os que ainda não têm resumo e agrupa os arquivos idênticos (seção 5.6)."],
    ["<b>Imprimir relatório</b>", "Gera o relatório em PDF (seção 5.8). Fica desabilitado com a lista vazia."],
], [0.3, 0.7])
p("Durante o cálculo, os controles da barra ficam desabilitados e um indicador giratório aparece à direita; "
  "eles voltam a ficar disponíveis quando todos os arquivos terminam.")

# --- 5. Operação ------------------------------------------------------------------
h1("5. Operação passo a passo")
h2("5.1 Adicionar arquivos")
p("Há três formas de incluir arquivos na lista:")
itens([
    "clicar em <b>Adicionar arquivos</b> e selecionar um ou mais arquivos (use <i>Ctrl</i> ou <i>Shift</i> para seleção múltipla);",
    "<b>arrastar</b> arquivos do Explorador de Arquivos e soltá-los sobre a janela;",
    "arrastar arquivos sobre o <b>ícone do programa</b> (ou do atalho) — o programa abre já com eles na lista. "
    "O mesmo vale pela linha de comando: <font name='Mono'>calculadora-hash.exe arquivo1 arquivo2 …</font>.",
])
p("Pastas e arquivos que já estão na lista são ignorados; a barra de status informa quantos itens foram "
  "adicionados e quantos foram ignorados. O primeiro arquivo é selecionado automaticamente.")
figura("02-arquivos-adicionados.png", "Cinco arquivos adicionados, aguardando o cálculo (situação “Pendente”).")
nota("Nota:", "para incluir o conteúdo de uma pasta inteira, abra a pasta no Explorador, selecione os arquivos "
     "(<i>Ctrl+A</i>) e arraste-os para a janela.")

h2("5.2 Escolher o algoritmo")
p("Selecione o algoritmo na caixa <b>Algoritmo</b>. O padrão é <b>SHA-256</b>. Ao trocar o algoritmo, os "
  "resumos e as comparações já exibidos são descartados, pois deixam de corresponder ao algoritmo escolhido. "
  "O título da coluna de resumo acompanha a escolha (ex.: <i>Hash (SHA-512)</i>).")
p("Para registrar dois algoritmos para os mesmos arquivos (prática adotada por alguns protocolos periciais, "
  "como MD5 + SHA-256), calcule com o primeiro, troque o algoritmo e calcule novamente: os arquivos "
  "<font name='Mono'>.txt</font> têm nomes distintos por algoritmo e coexistem na pasta.")

h2("5.3 Processos simultâneos")
p("Define quantos arquivos são processados em paralelo. O valor inicial é o número de núcleos lógicos do "
  "processador, limitado a 4; o máximo permitido é 64. Cada processo retira o próximo arquivo de uma fila "
  "comum, de modo que arquivos pequenos não esperam pelos grandes. Para alterar, clique no campo e digite o "
  "valor, ou arraste o mouse horizontalmente sobre ele. Passe o mouse sobre o campo para ver quantos núcleos "
  "o computador possui. Orientações de ajuste estão na seção 8.")

h2("5.4 Calcular o hash")
p("Clique em <b>Calcular hash</b>. Todos os arquivos da lista são (re)calculados. Cada arquivo é lido "
  "sequencialmente em blocos de 1 MiB, sem ser carregado inteiro na memória, o que permite processar "
  "arquivos de qualquer tamanho. O programa abre os arquivos <b>somente para leitura</b> — o conteúdo nunca é alterado.")
figura("03-calculando.png", "Cálculo em andamento: o arquivo maior mostra a barra de progresso; os demais já foram concluídos.")
p("Colunas da lista:")
tabela(["Coluna", "Conteúdo"], [
    ["#", "Número de ordem do arquivo na lista (usado na coluna Comparação)."],
    ["Arquivo", "Nome do arquivo. Passe o mouse para ver o caminho completo; clique para selecioná-lo."],
    ["Tamanho", "Tamanho em unidades binárias (1 KB = 1.024 bytes)."],
    ["Situação", "<i>Pendente</i>, <i>Na fila</i>, barra de progresso com percentual, <i>Concluído</i> (verde) ou <i>Erro</i> (vermelho; passe o mouse para ver o motivo)."],
    ["Tempo", "Duração do cálculo daquele arquivo (leitura + gravação do .txt)."],
    ["Hash (algoritmo)", "Resumo em hexadecimal minúsculo. O texto pode ser selecionado; o botão ao lado copia o hash."],
    ["Comparação", "Resultado da comparação (seção 5.6)."],
    ["Observação", "Gravação do .txt, conferência com o .txt anterior e mensagens de erro."],
    ["✖", "Remove o arquivo da lista (não apaga do disco). Desabilitado durante o cálculo."],
], [0.2, 0.8])
figura("04-calculo-concluido.png", "Cálculo concluído para todos os arquivos.")
p("Ao final, a barra de status informa quantos arquivos foram calculados e quantos apresentaram erro.")

h2("5.5 Arquivo .txt de resumo")
p("Com a opção <b>Salvar .txt na pasta do arquivo</b> marcada, o programa grava, na mesma pasta de cada "
  "arquivo, um arquivo de texto com o nome:")
codigo("<nome-do-arquivo>.<algoritmo>.txt        ex.: Contrato_assinado.pdf.sha256.txt")
p("O conteúdo segue o formato das ferramentas <font name='Mono'>sha256sum</font>/<font name='Mono'>md5sum</font> "
  "do GNU Coreutils [14] — resumo, espaço, asterisco (modo binário) e nome do arquivo:")
codigo("a375ce8e3bb8fa4688f88140283b64a6643cdc61bec99b8345a7b36ba1ab7343 *Contrato_assinado.pdf")
p("<b>Conferência automática:</b> se já existir um <font name='Mono'>.txt</font> de cálculo anterior, o programa "
  "compara o primeiro campo dele com o novo resumo (sem diferenciar maiúsculas e minúsculas) <i>antes</i> de "
  "sobrescrevê-lo, e informa o resultado na coluna <b>Observação</b>:")
tabela(["Mensagem", "Significado"], [
    ["Salvo em &lt;arquivo&gt;.txt.", "Resumo gravado; não havia .txt anterior."],
    ["Confere com o .txt anterior.", "O conteúdo do arquivo não mudou desde o registro anterior."],
    ["<font color='#B42318'><b>ATENÇÃO: difere do .txt anterior!</b></font>",
     "O conteúdo do arquivo <b>mudou</b> desde o registro anterior (ou o .txt foi editado). Investigue antes de prosseguir."],
    ["Erro ao salvar o .txt: …", "O resumo foi calculado, mas a pasta não permite gravação (mídia somente leitura, "
     "permissão negada, proteção contra ransomware etc.)."],
], [0.38, 0.62])
figura("05b-divergencia-txt.png", "Arquivo cujo resumo difere do .txt gravado anteriormente: o alerta aparece em vermelho na lista e no painel de detalhes.")
atencao("como o .txt é sobrescrito com o novo resumo, o alerta de divergência só aparece no cálculo em que a "
        "diferença é detectada. Registre-o (por exemplo, emitindo o relatório PDF) antes de recalcular. Se quiser "
        "preservar o registro original, desmarque <b>Salvar .txt na pasta do arquivo</b> antes de recalcular.")

h2("5.6 Comparar hashes")
p("Clique em <b>Comparar hashes</b>. O programa calcula somente os arquivos que ainda não têm resumo (sem gravar "
  "de novo os que já foram calculados) e, em seguida, agrupa os arquivos de conteúdo idêntico:")
itens([
    "arquivos iguais recebem a mesma cor no resumo e a indicação <i>= Igual a #n</i>, citando os números dos demais membros do grupo;",
    "arquivos sem par recebem <i>≠ Diferente dos demais</i>;",
    "a barra de status resume o resultado: todos iguais, todos diferentes ou quantidade de grupos;",
    "são necessários pelo menos dois arquivos com resumo calculado; arquivos com erro não participam.",
])
figura("05-comparacao.png", "Comparação: os arquivos #1 e #4 têm conteúdo idêntico (verde), embora tenham nomes diferentes.")
p("Adicionar ou remover arquivos limpa o resultado da comparação, que deve então ser refeita.")

h2("5.7 Painel de detalhes do arquivo selecionado")
p("Clique no número ou no nome de um arquivo para exibir, na faixa inferior, seu ícone (o mesmo do Explorador "
  "do Windows) e os metadados: nome, tipo, pasta, tamanho exato em bytes, datas de criação, modificação e "
  "último acesso, atributos do sistema de arquivos (ex.: <i>Somente leitura</i>, <i>Oculto</i>, "
  "<i>Arquivo morto</i>), situação, arquivo .txt, algoritmo, hash completo, comparação e observação.")
itens([
    "<b>Copiar caminho</b> copia o caminho completo do arquivo para a área de transferência;",
    "<b>Abrir pasta</b> abre o Explorador com o arquivo selecionado;",
    "o botão ao lado do hash copia o resumo.",
])
nota("Nota:", "a leitura do arquivo pode atualizar a data de <i>último acesso</i> registrada pelo NTFS, conforme "
     "a configuração do Windows. As datas de criação e modificação e o conteúdo não são alterados.")

h2("5.8 Relatório em PDF")
p("Clique em <b>Imprimir relatório</b>, escolha o local e confirme. O nome sugerido é "
  "<font name='Mono'>Relatorio de hash AAAA-MM-DD HH-MM-SS.pdf</font>, na pasta do primeiro arquivo da lista. "
  "Após salvar, o relatório é aberto no leitor de PDF padrão, de onde pode ser impresso. O relatório contém:")
itens([
    "cabeçalho com nome e versão do programa, algoritmo e data/hora de emissão;",
    "resumo: algoritmo, quantidade de arquivos (com hash e com erro), tamanho total e resultado da comparação;",
    "para cada arquivo: ícone, nome, tipo, pasta, tamanho em bytes, datas, atributos, situação, tempo de "
    "cálculo, resumo, comparação (com a cor do grupo), observação e nome do .txt (ou a indicação de que não existe).",
])
atencao("o relatório não é assinado digitalmente. Quando tiver finalidade probatória, assine-o com certificado "
        "ICP-Brasil [13] ou registre o hash do próprio PDF no documento oficial que o acompanha.")

h2("5.9 Janela Sobre")
p("O botão <b>Sobre</b> exibe versão, algoritmos, autor e licença. Dela é possível abrir este "
  "<b>Manual de Uso</b> (também disponível no menu Iniciar), o texto da <b>Licença</b>, a relação de <b>Componentes de terceiros</b> com as respectivas licenças, e "
  "<b>Copiar informações</b> (nome, versão, licença e sistema), útil ao relatar problemas. A tecla "
  "<i>Esc</i> fecha as janelas.")
figura("06-sobre.png", "Janela Sobre.", 0.85)

# --- 6. Verificação independente ----------------------------------------------------
h1("6. Conferência com outras ferramentas")
p("Por se tratar de algoritmos padronizados [1][2], qualquer ferramenta correta produz o mesmo resumo. Em "
  "procedimentos formais, recomenda-se conferir ao menos um resultado com uma ferramenta independente.")
h3("PowerShell (Windows) [15]")
codigo("Get-FileHash .\\Contrato_assinado.pdf -Algorithm SHA256\n"
       "Get-FileHash .\\*.zip -Algorithm SHA512 | Format-List")
h3("certutil (Windows) [15]")
codigo("certutil -hashfile Contrato_assinado.pdf SHA256")
h3("GNU Coreutils (Linux, WSL, Git Bash) [14]")
codigo("sha256sum Contrato_assinado.pdf\n"
       "sha256sum -c Contrato_assinado.pdf.sha256.txt      # confere usando o .txt gerado pelo rHash")
p("O <font name='Mono'>Get-FileHash</font> exibe o resumo em letras maiúsculas e o rHash, em minúsculas; a "
  "representação hexadecimal não diferencia maiúsculas de minúsculas, portanto os valores são equivalentes. "
  "Para comparar visualmente, confira todos os caracteres — ou cole os dois valores em uma ferramenta de comparação.")

# --- 7. Boas práticas --------------------------------------------------------------
h1("7. Boas práticas")
h2("7.1 Uso geral")
itens([
    "Prefira <b>SHA-256</b> (padrão) ou <b>SHA-512</b>. Use MD5 ou SHA-1 apenas quando precisar conferir um valor "
    "de referência já registrado nesses algoritmos [5][9][10].",
    "Obtenha o resumo de referência por canal confiável e independente do arquivo (seção 2.3).",
    "Compare o resumo <b>inteiro</b>. Conferir apenas os primeiros e últimos caracteres reduz a segurança.",
    "Mantenha o <font name='Mono'>.txt</font> junto do arquivo ao arquivar ou transferir: ele permite a "
    "conferência futura, inclusive com <font name='Mono'>sha256sum -c</font>.",
    "Emita o relatório PDF para documentar a verificação (data, hora, algoritmo e resultados).",
])
h2("7.2 Evidência digital e cadeia de custódia")
p("O Código de Processo Penal, com a redação dada pela Lei nº 13.964/2019, define a cadeia de custódia como o "
  "conjunto de procedimentos para manter e documentar a história cronológica do vestígio, da coleta ao descarte "
  "(arts. 158-A a 158-F) [12]. Para vestígios digitais, a ABNT NBR ISO/IEC 27037 [11] e o NIST SP 800-86 [16] "
  "recomendam o uso de funções hash para demonstrar que o material não foi alterado entre as etapas. Ao usar o "
  "rHash nesse contexto:")
itens([
    "<b>Não grave na mídia original.</b> Desmarque <b>Salvar .txt na pasta do arquivo</b> ao calcular "
    "diretamente sobre mídia apreendida ou original: com a opção marcada, o programa cria arquivos novos na mesma pasta.",
    "Sempre que possível, acesse a mídia original por meio de <b>bloqueador de escrita</b> (<i>write blocker</i>) "
    "e trabalhe sobre cópia ou imagem forense, conferindo que o hash da cópia é igual ao do original [11][16].",
    "Lembre que a leitura pode atualizar a data de último acesso no NTFS (seção 5.7) — mais um motivo para o "
    "bloqueador de escrita.",
    "Registre o algoritmo, o resumo completo, a data/hora e o responsável. O relatório PDF reúne essas "
    "informações; anexe-o ao registro de custódia e, se for o caso, assine-o digitalmente [13].",
    "Utilize SHA-256 ou SHA-512. Se o protocolo do órgão exigir também MD5 ou SHA-1, calcule ambos (seção 5.2).",
    "Confira os resultados com uma ferramenta independente (seção 6).",
])
atencao("o rHash é uma ferramenta de apoio, distribuída sem garantia (Licença MIT) e não homologada por órgão "
        "pericial. Siga sempre os procedimentos operacionais padrão da sua instituição.")

# --- 8. Desempenho --------------------------------------------------------------------
h1("8. Desempenho e ajuste de processos simultâneos")
p("O tempo total depende principalmente da <b>velocidade de leitura</b> da unidade de armazenamento e, em "
  "unidades muito rápidas, da velocidade do processador no algoritmo escolhido. Paralelizar ajuda quando a "
  "unidade atende bem a leituras simultâneas (SSD, especialmente NVMe) ou quando há muitos arquivos pequenos; "
  "em discos rígidos mecânicos, leituras simultâneas forçam o movimento do cabeçote e podem tornar o "
  "processo <b>mais lento</b>.")
tabela(["Armazenamento", "Sugestão inicial", "Observação"], [
    ["Disco rígido (HD) mecânico", "1 a 2", "Valores altos aumentam o tempo de busca do cabeçote."],
    ["SSD SATA", "2 a 4", "Ganho moderado; a interface SATA limita a taxa total."],
    ["SSD NVMe", "4 a 8 ou mais", "Pode ser limitado pelo processador; teste valores maiores."],
    ["Pendrive, cartão de memória", "1 a 2", "Controladores simples não se beneficiam de paralelismo."],
    ["Pasta de rede", "2 a 4", "Limitado pela rede e pelo servidor."],
    ["Arquivos em unidades diferentes", "1 a 2 por unidade", "Cada unidade lê em paralelo com as demais."],
], [0.33, 0.2, 0.47])
p("Os valores são pontos de partida. Para encontrar o melhor ajuste em seu equipamento, calcule o mesmo conjunto "
  "de arquivos com valores diferentes e compare os tempos da coluna <b>Tempo</b> e o tempo total. Lembre que "
  "o Windows mantém em memória (cache) arquivos lidos recentemente, o que torna a segunda leitura mais rápida "
  "e pode distorcer a comparação.")

# --- 9. Problemas ---------------------------------------------------------------------
h1("9. Solução de problemas")
tabela(["Sintoma", "Causa provável", "Solução"], [
    ["Situação <i>Erro</i> com “acesso negado”",
     "Arquivo em uso exclusivo por outro programa ou sem permissão de leitura.",
     "Feche o programa que usa o arquivo ou copie-o para outra pasta; verifique as permissões."],
    ["“Erro ao salvar o .txt”",
     "Pasta sem permissão de escrita, mídia somente leitura (CD/DVD, bloqueador de escrita) ou "
     "<i>Acesso controlado a pastas</i> do Microsoft Defender.",
     "Desmarque <b>Salvar .txt</b>; o resumo continua sendo calculado e pode ser registrado pelo relatório PDF."],
    ["“ATENÇÃO: difere do .txt anterior!”",
     "O arquivo foi modificado (ou substituído) após o registro anterior, ou o .txt foi editado.",
     "Não descarte o resultado: emita o relatório, apure a causa e confira com a referência original."],
    ["Arquivo arrastado não aparece",
     "Foi arrastada uma pasta, ou o arquivo já estava na lista; arrastar durante o cálculo também é ignorado.",
     "Selecione os arquivos dentro da pasta; aguarde o fim do cálculo."],
    ["Cálculo lento", "Muitos processos simultâneos em HD mecânico, pendrive ou rede.",
     "Reduza <b>Processos simultâneos</b> (seção 8)."],
    ["“São necessários pelo menos 2 arquivos com hash para comparar.”",
     "Lista com um único arquivo ou demais arquivos com erro.", "Adicione mais arquivos ou resolva os erros."],
    ["Aviso do SmartScreen ao instalar", "Instalador sem assinatura de código comercial.",
     "Confira o hash do instalador (seção 3.3)."],
    ["Janela não abre ou fica em branco", "Driver de vídeo desatualizado ou sem OpenGL 2.0.",
     "Atualize o driver de vídeo."],
], [0.27, 0.36, 0.37])

# --- 10. FAQ ------------------------------------------------------------------------------
h1("10. Perguntas frequentes")
faq = [
    ("O programa altera meus arquivos?",
     "Não. Os arquivos são abertos somente para leitura. O programa apenas cria (ou substitui) o "
     "<font name='Mono'>.txt</font> de resumo, quando a opção estiver marcada, e o relatório PDF, onde você escolher."),
    ("Renomear o arquivo muda o hash?",
     "Não. O resumo depende só do conteúdo. Porém, o <font name='Mono'>.txt</font> leva o nome do arquivo; após "
     "renomear, o programa criará um novo .txt com o novo nome."),
    ("Dois arquivos diferentes podem ter o mesmo SHA-256?",
     "Teoricamente sim, pois há infinitos conteúdos e uma quantidade finita de resumos; mas não se conhece "
     "nenhuma colisão de SHA-256, e encontrá-la exigiria da ordem de 2<super>128</super> operações [1][8]."),
    ("Por que o hash de um mesmo documento salvo duas vezes é diferente?",
     "Muitos formatos (PDF, DOCX, ZIP) gravam data, hora ou identificadores internos ao salvar. Mesmo com texto "
     "visivelmente igual, os bytes diferem — e o resumo também."),
    ("Qual a diferença entre Calcular hash e Comparar hashes?",
     "<b>Calcular hash</b> recalcula todos os arquivos (e confere com o .txt anterior). <b>Comparar hashes</b> "
     "calcula apenas os que faltam e então agrupa os iguais."),
    ("O programa calcula hash de pastas?",
     "Não. O resumo é calculado arquivo por arquivo. Selecione os arquivos da pasta e adicione-os à lista."),
    ("O programa envia dados pela internet?",
     "Não. Todo o processamento é local e o programa não realiza conexões de rede."),
]
for pergunta, resposta in faq:
    story.append(KeepTogether([Paragraph(pergunta, S["h3"]), Paragraph(resposta, S["corpo"])]))

# --- 11. Licença --------------------------------------------------------------------------
h1("11. Licença, garantia e créditos")
p(f"Copyright © {HOJE.year} {AUTOR}. O rHash é distribuído sob a <b>Licença MIT</b>: é permitido, "
  "gratuitamente, usar, copiar, modificar, mesclar, publicar, distribuir, sublicenciar e vender cópias do "
  "software, desde que o aviso de direitos autorais e o texto da licença sejam mantidos em todas as cópias ou "
  "partes substanciais. O texto completo está no arquivo <font name='Mono'>LICENSE.txt</font> e na janela "
  "<b>Sobre</b> → <b>Licença</b>.")
p("<b>Isenção de garantia.</b> O software é fornecido “como está”, sem garantia de qualquer tipo, expressa ou "
  "implícita. Em nenhuma hipótese o autor será responsável por reclamações, danos ou outras responsabilidades "
  "decorrentes do uso.")
p("<b>Componentes de terceiros.</b> O programa incorpora bibliotecas de código aberto (entre elas egui/eframe, "
  "RustCrypto <font name='Mono'>md-5</font>, <font name='Mono'>sha1</font> e <font name='Mono'>sha2</font>, "
  "rfd e chrono), sob licenças MIT, Apache-2.0 e outras compatíveis. A relação completa e os textos das licenças "
  "estão em <font name='Mono'>THIRD-PARTY-NOTICES.txt</font> e em <b>Sobre</b> → <b>Componentes de terceiros</b>.")
p("<b>Sobre o projeto.</b> Software desenvolvido por Leonidio Alves de Moraes Junior, Major da Polícia Militar do "
  "Estado de Goiás, como atividade de treinamento em codificação, com apoio de ferramentas de geração de código "
  "baseadas no Claude (Anthropic). Trata-se de iniciativa pessoal do autor: não é produto oficial da Polícia "
  "Militar do Estado de Goiás nem de qualquer outro órgão público.")

# --- 12. Glossário e referências -----------------------------------------------------------
h1("12. Glossário e referências técnicas")
h2("12.1 Glossário")
tabela(["Termo", "Definição"], [
    ["Hash / resumo", "Valor de tamanho fixo calculado a partir do conteúdo de um arquivo por uma função hash criptográfica."],
    ["Hexadecimal", "Representação em base 16 (0–9, a–f); cada caractere corresponde a 4 bits do resumo."],
    ["Colisão", "Dois conteúdos diferentes que produzem o mesmo resumo."],
    ["Bloqueador de escrita", "Dispositivo ou software que permite ler uma mídia impedindo qualquer gravação nela."],
    ["Cadeia de custódia", "Procedimentos que documentam a história cronológica de um vestígio, da coleta ao descarte (CPP, art. 158-A)."],
    ["Imagem forense", "Cópia bit a bit de uma mídia, cuja fidelidade é demonstrada por hash."],
    ["SHA-NI", "Extensões dos processadores x86 que aceleram SHA-1 e SHA-256 em hardware."],
    ["MiB", "Mebibyte: 1.048.576 bytes (2<super>20</super>)."],
], [0.25, 0.75])
h2("12.2 Referências técnicas")
refs = [
    "NATIONAL INSTITUTE OF STANDARDS AND TECHNOLOGY (NIST). <b>FIPS PUB 180-4: Secure Hash Standard (SHS)</b>. "
    "Gaithersburg, ago. 2015. DOI: 10.6028/NIST.FIPS.180-4.",
    "RIVEST, R. <b>RFC 1321: The MD5 Message-Digest Algorithm</b>. IETF, abr. 1992.",
    "EASTLAKE, D.; JONES, P. <b>RFC 3174: US Secure Hash Algorithm 1 (SHA1)</b>. IETF, set. 2001.",
    "EASTLAKE, D.; HANSEN, T. <b>RFC 6234: US Secure Hash Algorithms (SHA and SHA-based HMAC and HKDF)</b>. IETF, mai. 2011.",
    "TURNER, S.; CHEN, L. <b>RFC 6151: Updated Security Considerations for the MD5 Message-Digest and the "
    "HMAC-MD5 Algorithms</b>. IETF, mar. 2011.",
    "WANG, X.; YU, H. How to Break MD5 and Other Hash Functions. In: <b>EUROCRYPT 2005</b>. "
    "Lecture Notes in Computer Science, v. 3494. Springer, 2005.",
    "STEVENS, M.; BURSZTEIN, E.; KARPMAN, P.; ALBERTINI, A.; MARKOV, Y. The First Collision for Full SHA-1. "
    "In: <b>CRYPTO 2017</b>. Lecture Notes in Computer Science, v. 10401. Springer, 2017.",
    "NIST. <b>SP 800-107 Rev. 1: Recommendation for Applications Using Approved Hash Algorithms</b>. ago. 2012.",
    "NIST. <b>SP 800-131A Rev. 2: Transitioning the Use of Cryptographic Algorithms and Key Lengths</b>. mar. 2019.",
    "NIST. <b>NIST Retires SHA-1 Cryptographic Algorithm</b>. Comunicado, 15 dez. 2022.",
    "ASSOCIAÇÃO BRASILEIRA DE NORMAS TÉCNICAS. <b>ABNT NBR ISO/IEC 27037:2013</b> — Tecnologia da informação — "
    "Técnicas de segurança — Diretrizes para identificação, coleta, aquisição e preservação de evidência digital. Rio de Janeiro, 2013.",
    "BRASIL. <b>Decreto-Lei nº 3.689, de 3 de outubro de 1941 (Código de Processo Penal)</b>, arts. 158-A a 158-F, "
    "incluídos pela Lei nº 13.964, de 24 de dezembro de 2019.",
    "BRASIL. <b>Medida Provisória nº 2.200-2, de 24 de agosto de 2001</b>. Institui a Infraestrutura de Chaves "
    "Públicas Brasileira — ICP-Brasil.",
    "FREE SOFTWARE FOUNDATION. <b>GNU Coreutils Manual</b> — seções <i>md5sum invocation</i> e <i>sha2 utilities</i>.",
    "MICROSOFT. <b>Get-FileHash</b> (módulo Microsoft.PowerShell.Utility) e <b>certutil</b>. Documentação Microsoft Learn.",
    "KENT, K.; CHEVALIER, S.; GRANCE, T.; DANG, H. <b>NIST SP 800-86: Guide to Integrating Forensic Techniques "
    "into Incident Response</b>. NIST, ago. 2006.",
]
for i, r in enumerate(refs, 1):
    p(f"[{i}]&nbsp;&nbsp;{r}", "ref")


# =============================================================================
def main():
    SAIDA.parent.mkdir(parents=True, exist_ok=True)
    doc = Doc(SAIDA)
    doc.multiBuild(story)
    tmp = RAIZ / "target" / "_icone_manual.png"
    if tmp.exists():
        os.remove(tmp)
    print(f"Gerado: {SAIDA} ({SAIDA.stat().st_size // 1024} KB)")


if __name__ == "__main__":
    main()
