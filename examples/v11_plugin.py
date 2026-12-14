"""Four-key overlay. Enable this plugin in a profile after granting permission."""
import time
from k500_api import Client, layer, profile

with Client("example.wasd", "Ejemplo WASD", kind="plugin", keys=[36,55,56,57]) as api:
    overlay=layer("breathe",(0,1,0.5))
    overlay.update(period_ms=1500,intensity_min=.15,intensity_max=1,blend="screen")
    desired=profile("example.wasd.pulse","Pulso WASD",[overlay])
    group=api.group();result=api.put(desired,group["revision"])
    api.activate(desired["id"],result["revision"])
    print("Habilita 'Ejemplo WASD' en Perfiles > Plugins. Activo durante 30 segundos.")
    time.sleep(30)
