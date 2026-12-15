using System;
using System.ComponentModel;
using System.Diagnostics;
using System.Runtime.InteropServices;

public static class BrowserTestJob {
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern IntPtr CreateJobObject(IntPtr attributes, string name);

    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool SetInformationJobObject(IntPtr job, int type, byte[] info, uint size);

    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool AssignProcessToJobObject(IntPtr job, IntPtr process);

    [DllImport("kernel32.dll")]
    static extern bool CloseHandle(IntPtr handle);

    public static void Watch(int pid) {
        using (var runner = Process.GetProcessById(pid)) {
            var job = CreateJobObject(IntPtr.Zero, null);
            if (job == IntPtr.Zero) throw new Win32Exception();
            try {
                // JOBOBJECT_EXTENDED_LIMIT_INFORMATION, with KILL_ON_JOB_CLOSE.
                var limits = new byte[IntPtr.Size == 8 ? 144 : 112];
                BitConverter.GetBytes(0x2000u).CopyTo(limits, 16);
                if (!SetInformationJobObject(job, 9, limits, (uint)limits.Length))
                    throw new Win32Exception();
                if (!AssignProcessToJobObject(job, runner.Handle))
                    throw new Win32Exception();
                Console.WriteLine("ready");
                Console.Out.Flush();
                runner.WaitForExit();
            } finally {
                CloseHandle(job);
            }
        }
    }
}
