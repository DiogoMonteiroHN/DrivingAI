# Janela animada para o teste dos clips no Windows (`src/teste_windows.rs`): compila um
# programa pequeno, com nome próprio, para o teste o procurar como a app procura o jogo.
# Correr no Windows PowerShell 5.1 (o `pwsh` não gera executáveis com o Add-Type).
#
# A janela tira a toda a gente o acesso ao próprio processo, como o antitrapaça de um jogo:
# quem precisar de o abrir para saber de quem é a janela não a encontra. Sai logo se não
# conseguir: 3, o Windows não deixou; 4, quem corre o teste abre na mesma (tem a permissão de
# depuração ligada, que passa por cima disto).
param([Parameter(Mandatory = $true)] [string] $Saida)
$ErrorActionPreference = 'Stop'

$codigo = @'
using System;
using System.Diagnostics;
using System.Drawing;
using System.Runtime.InteropServices;
using System.Security.AccessControl;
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

    [DllImport("kernel32.dll")]
    static extern IntPtr GetCurrentProcess();
    [DllImport("kernel32.dll")]
    static extern uint GetCurrentProcessId();
    [DllImport("kernel32.dll")]
    static extern IntPtr OpenProcess(uint acesso, bool herdar, uint processo);
    [DllImport("kernel32.dll")]
    static extern bool CloseHandle(IntPtr h);
    [DllImport("advapi32.dll")]
    static extern bool SetKernelObjectSecurity(IntPtr objeto, uint partes, byte[] descritor);

    const uint DACL_SECURITY_INFORMATION = 4;
    const uint PROCESS_VM_READ = 0x0010;
    const uint PROCESS_QUERY_INFORMATION = 0x0400;

    // So o sistema (SY) fica com acesso a este processo. O teste fecha a janela com o acesso
    // que recebeu ao abri-la.
    static bool Trancar()
    {
        RawSecurityDescriptor d = new RawSecurityDescriptor("D:P(A;;0x1fffff;;;SY)");
        byte[] b = new byte[d.BinaryLength];
        d.GetBinaryForm(b, 0);
        return SetKernelObjectSecurity(GetCurrentProcess(), DACL_SECURITY_INFORMATION, b);
    }

    // Abre-se a si proprio (nunca outro programa) com o que a 0.2.1 pedia ao jogo. As
    // permissoes sao as do teste, que abriu esta janela: se aqui falha, la tambem falhava.
    static bool AindaSeAbre()
    {
        IntPtr p = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, false, GetCurrentProcessId());
        if (p == IntPtr.Zero) { return false; }
        CloseHandle(p);
        return true;
    }

    [STAThread]
    public static int Main()
    {
        if (!Trancar()) { return 3; }
        if (AindaSeAbre()) { return 4; }
        Application.Run(new JanelaAnimada());
        return 0;
    }
}
'@

Add-Type -TypeDefinition $codigo -ReferencedAssemblies System.Windows.Forms, System.Drawing `
    -OutputAssembly $Saida -OutputType WindowsApplication
