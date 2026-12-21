using System;
using System.Text;

namespace K500
{
    // Console fixture for the production Bridge; never creates a window or sends USB reports.
    static class StartupTest
    {
        [STAThread]
        public static int Main(string[] args)
        {
            Console.OutputEncoding = Encoding.UTF8;
            Bridge.PipeName = args[0];
            try
            {
                var result = J.D(Bridge.Call(J.Obj("op", args[1])).GetAwaiter().GetResult());
                Console.WriteLine(J.Json(J.Obj("kind", "approved", "version", result["version"])));
            }
            catch (HostLocationException e)
            {
                Console.WriteLine(J.Json(J.Obj("kind", "host_location", "editor", e.EditorPath)));
            }
            catch (InvalidOperationException)
            {
                Console.WriteLine(J.Json(J.Obj("kind", "denied")));
            }
            return 0;
        }
    }
}
