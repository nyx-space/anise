-- Example Dhall meta "kernel"
let MetaFile
    : Type
    = { uri : Text, crc32 : Optional Natural }

let NyxAsset
    : Text -> Text
    = \(file : Text) -> "https://public-data.nyxspace.com/kernels/${file}"

let JplAsset
    : Text -> Text
    = \(file : Text) ->
        "https://naif.jpl.nasa.gov/pub/naif/generic_kernels/${file}"

let buildNyxAsset
    : Text -> MetaFile
    = \(file : Text) ->
        let crc32 = None Natural

        let uri
            : Text
            = NyxAsset file

        let thisAsset
            : MetaFile
            = { uri, crc32 }

        in  thisAsset

let buildJplAsset
    : Text -> MetaFile
    = \(file : Text) ->
        let crc32 = None Natural

        let uri
            : Text
            = JplAsset file

        let thisAsset
            : MetaFile
            = { uri, crc32 }

        in  thisAsset

in  { files =
      [ buildNyxAsset "spk/de440s.bsp"
      , buildNyxAsset "anise/1.0.0/pck11_earth_iers_tt.pca"
      , buildNyxAsset "anise/1.0.0/moon_fk_de440_250416.epa"
      , buildJplAsset "pck/earth_latest_high_prec.bpc"
      ]
    }
