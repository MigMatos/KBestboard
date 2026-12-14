using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading.Tasks;

namespace K500
{
    public partial class StudioWindow
    {
        long conflictRevision = -1;
        async Task SynchronizeRemote(long remoteRevision)
        {
            if (remoteRevision == revision || remoteRevision == conflictRevision || saving || modalEditing || zoneWindow != null) return;
            var remote = J.D(await Bridge.Call(J.Obj("op", "hello")));
            object merged;
            if (!MergeRemoteValue(J.Parse(savedSnapshot), config, remote["config"], out merged))
            {
                conflictRevision = (long)J.N(remote["revision"]);
                Notify("Una aplicación cambió datos que también estás editando. Exporta tu borrador o recarga el guardado desde Perfiles → Organizar.", true);
                return;
            }
            config = J.D(merged); savedSnapshot = J.Json(remote["config"]); revision = (long)J.N(remote["revision"]);
            dirty = J.Json(config) != savedSnapshot; undo.Clear(); redo.Clear(); BuildUI();
            Notify(dirty ? "Cambios externos recibidos. Tu borrador se conserva." : "Subperfiles y configuración sincronizados.");
        }
        static bool MergeRemoteValue(object baseline, object local, object remote, out object merged)
        {
            if (J.Json(local) == J.Json(baseline)) { merged = J.Clone(remote); return true; }
            if (J.Json(remote) == J.Json(baseline) || J.Json(remote) == J.Json(local)) { merged = J.Clone(local); return true; }
            var b = baseline as Dictionary<string, object>; var l = local as Dictionary<string, object>; var r = remote as Dictionary<string, object>;
            if (b != null && l != null && r != null)
            {
                var result = new Dictionary<string, object>();
                foreach (var key in b.Keys.Concat(l.Keys).Concat(r.Keys).Distinct())
                {
                    object bv = b.ContainsKey(key) ? b[key] : null, lv = l.ContainsKey(key) ? l[key] : null, rv = r.ContainsKey(key) ? r[key] : null, value;
                    if (!MergeRemoteValue(bv, lv, rv, out value)) { merged = null; return false; }
                    if (l.ContainsKey(key) || r.ContainsKey(key)) result[key] = value;
                }
                merged = result; return true;
            }
            var ba = baseline as List<object>; var la = local as List<object>; var ra = remote as List<object>;
            Func<List<object>, bool> identified = a => a != null && a.All(v => v is Dictionary<string, object> && J.D(v).ContainsKey("id"));
            if (identified(ba) && identified(la) && identified(ra))
            {
                var result = new List<object>();
                var ids = ra.Select(v => J.S(J.D(v)["id"])).Concat(la.Select(v => J.S(J.D(v)["id"]))).Distinct();
                foreach (string id in ids)
                {
                    object bv = ba.FirstOrDefault(v => J.S(J.D(v)["id"]) == id), lv = la.FirstOrDefault(v => J.S(J.D(v)["id"]) == id), rv = ra.FirstOrDefault(v => J.S(J.D(v)["id"]) == id), value;
                    if (!MergeRemoteValue(bv, lv, rv, out value)) { merged = null; return false; }
                    if (value != null) result.Add(value);
                }
                merged = result; return true;
            }
            merged = null; return false;
        }
    }
}
