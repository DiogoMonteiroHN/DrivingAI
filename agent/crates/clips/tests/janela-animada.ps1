# Janela animada para o teste dos clips no Windows (`src/teste_windows.rs`): compila um
# programa pequeno, com nome próprio, para o teste o procurar como a app procura o jogo.
# Correr no Windows PowerShell 5.1 (o `pwsh` não gera executáveis com o Add-Type).
param([Parameter(Mandatory = $true)] [string] $Saida)
$ErrorActionPreference = 'Stop'

$codigo = @'
using System;
using System.Diagnostics;
using System.Drawing;
using System.Windows.Forms;

public class JanelaAnimada : Form
{
    readonly Stopwatch relogio = Stopwatch.StartNew();
    readonly Random acaso = new Random(1);
    readonly Timer cadencia = new Timer();

    public JanelaAnimada()
    {
        Text = "LapsMate: janela de teste";
        FormBorderStyle = FormBorderStyle.None;
        StartPosition = FormStartPosition.Manual;
        // O ecra dos runners do GitHub tem 1024x768.
        Bounds = new Rectangle(0, 0, 1024, 768);
        DoubleBuffered = true;
        cadencia.Interval = 15;
        cadencia.Tick += delegate
        {
            // Se o teste morrer a meio, a janela nao fica aberta para sempre.
            if (relogio.Elapsed.TotalSeconds > 150) { Close(); } else { Invalidate(); }
        };
        cadencia.Start();
    }

    protected override void OnPaint(PaintEventArgs e)
    {
        double t = relogio.Elapsed.TotalSeconds;
        // O fundo muda de cor devagar: duas imagens com segundos de diferenca nunca sao iguais.
        int v = (int)(127 + 100 * Math.Sin(t / 3));
        e.Graphics.Clear(Color.FromArgb(v, 90, 255 - v));
        // Muita coisa a mexer, como num jogo (um ecra parado gasta quase nada a codificar).
        for (int i = 0; i < 150; i++)
        {
            using (SolidBrush b = new SolidBrush(Color.FromArgb(acaso.Next(256), acaso.Next(256), acaso.Next(256))))
            {
                e.Graphics.FillRectangle(b, acaso.Next(1024), acaso.Next(768), 40, 40);
            }
        }
        e.Graphics.FillRectangle(Brushes.White, (int)(t * 200) % 924, 334, 100, 100);
    }

    [STAThread]
    public static void Main()
    {
        Application.Run(new JanelaAnimada());
    }
}
'@

Add-Type -TypeDefinition $codigo -ReferencedAssemblies System.Windows.Forms, System.Drawing `
    -OutputAssembly $Saida -OutputType WindowsApplication
