# Gunwitch cursor

Una brujita navideña que vuela junto al puntero en Windows. Hecha en Rust.

- Gira, vuela, saluda, se marea si sacudes el ratón y se duerme si lo dejas quieto.
- **Clic izquierdo:** dispara tres estrellas con la trompeta. **Clic derecho:** una con la pistola. Vuelan hasta el puntero y estallan.
- **Disparos seguidos:** la empujan hacia atrás.
- **Rueda:** da vueltas en círculo mientras la mueves.
- **Arrastrar o seleccionar:** el puntero deja una estela de estrellas.
- Cambia la flecha, la mano y el cursor de texto por estrellas animadas. Al cerrarla vuelven tus cursores.
- Se oculta sola en juegos y a pantalla completa, por un portal navideño.

## Uso

Abre `gunwitch-cursor.exe`. Para cerrarla, ábrelo otra vez.

Para que arranque con Windows, pon en la carpeta de inicio (`shell:startup`) un acceso directo a `gunwitch-cursor.exe --inicio`. Si la cierras tú, no volverá a abrirse sola hasta que la abras otra vez; lo recuerda con un archivo vacío, `apagada`, junto al programa.

Si el programa se cierra a la fuerza, la estrella puede quedarse como cursor: abre y cierra la brujita, o vuelve a iniciar sesión.

## Qué hace en tu PC

Lee la posición, los botones y la rueda del ratón, y mira qué ventana está activa para saber si es un juego (también consulta la lista de juegos que guarda Windows en el registro). No se conecta a internet, no guarda lo que haces y no se añade al inicio de Windows.

El `.exe` no está firmado, así que Windows o tu antivirus pueden avisar. No desactives el antivirus: si tienes dudas, compílala tú.

## Compilar

Con [Rust](https://rustup.rs) y las herramientas de C++ de Visual Studio:

```
cargo test
cargo build --release
```

`arte/recortar.py` (Python con numpy, scipy y Pillow, ejecutado desde `arte/`) genera `atlas.png` y `huesos.rs` a partir de los dibujos.

## Créditos

Proyecto de fans, sin ánimo de lucro y sin relación con los creadores de Dungeon Defenders 2, a quienes pertenece el personaje Gunwitch. Los dibujos se generaron con IA.
