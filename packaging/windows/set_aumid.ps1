param([string]$ShortcutPath, [string]$AppId = "com.smidvi.desktop")
$ErrorActionPreference = "Stop"
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
using System.Runtime.InteropServices.ComTypes;
using System.Text;
[ComImport, Guid("00021401-0000-0000-C000-000000000046")] public class ShellLink {}
[ComImport, InterfaceType(ComInterfaceType.InterfaceIsIUnknown), Guid("000214F9-0000-0000-C000-000000000046")]
public interface IShellLinkW {
 void GetPath([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder pszFile, int cchMaxPath, out IntPtr pfd, uint fFlags);
 void GetIDList(out IntPtr ppidl); void SetIDList(IntPtr pidl);
 void GetDescription([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder pszName, int cchMaxName);
 void SetDescription([MarshalAs(UnmanagedType.LPWStr)] string pszName);
 void GetWorkingDirectory([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder pszDir, int cchMaxPath);
 void SetWorkingDirectory([MarshalAs(UnmanagedType.LPWStr)] string pszDir);
 void GetArguments([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder pszArgs, int cchMaxPath);
 void SetArguments([MarshalAs(UnmanagedType.LPWStr)] string pszArgs);
 void GetHotkey(out short pwHotkey); void SetHotkey(short wHotkey);
 void GetShowCmd(out int piShowCmd); void SetShowCmd(int iShowCmd);
 void GetIconLocation([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder pszIconPath, int cchIconPath, out int piIcon);
 void SetIconLocation([MarshalAs(UnmanagedType.LPWStr)] string pszIconPath, int iIcon);
 void SetRelativePath([MarshalAs(UnmanagedType.LPWStr)] string pszPathRel, int dwReserved);
 void Resolve(IntPtr hwnd, int fFlags); void SetPath([MarshalAs(UnmanagedType.LPWStr)] string pszFile);
}
[ComImport, InterfaceType(ComInterfaceType.InterfaceIsIUnknown), Guid("886D8EEB-8CF2-4446-8D02-CDBA1DBDCF99")]
public interface IPropertyStore {
 void GetCount(out uint cProps); void GetAt(uint iProp, out PropertyKey pkey);
 void GetValue(ref PropertyKey key, out PropVariant pv);
 void SetValue(ref PropertyKey key, ref PropVariant pv); void Commit();
}
[StructLayout(LayoutKind.Sequential, Pack = 4)] public struct PropertyKey { public Guid fmtid; public uint pid; }
[StructLayout(LayoutKind.Explicit)] public struct PropVariant { [FieldOffset(0)] public ushort vt; [FieldOffset(8)] public IntPtr pointerValue; }
public static class ShortcutHelper {
 static Guid PKEY_AppUserModel_ID = new Guid("9F4C2855-9F79-4B39-A8D0-E1D42DE1D5F3");
 public static void Set(string lnk, string appId) {
  var link = (IShellLinkW)new ShellLink();
  ((IPersistFile)link).Load(lnk, 2);
  var store = (IPropertyStore)link;
  var key = new PropertyKey { fmtid = PKEY_AppUserModel_ID, pid = 5 };
  var pv = new PropVariant { vt = 31, pointerValue = Marshal.StringToCoTaskMemUni(appId) };
  store.SetValue(ref key, ref pv);
  Marshal.FreeCoTaskMem(pv.pointerValue);
  store.Commit();
  ((IPersistFile)link).Save(lnk, true);
 }
}
"@
[ShortcutHelper]::Set($ShortcutPath, $AppId)
Write-Output "aumid set"
