import QtQuick
import QtQuick.Shapes
import Seaglass

/// Points down to what is open below it, or else on along the line.
Shape {
    id: fold

    required property bool open
    property bool fromRight: false

    width: 10
    height: 10
    preferredRendererType: Shape.CurveRenderer
    ShapePath {
        strokeColor: Look.dim
        strokeWidth: 1.5
        fillColor: "transparent"
        capStyle: ShapePath.RoundCap
        joinStyle: ShapePath.RoundJoin
        PathSvg {
            path: fold.open ? "M1.5 3.5L5 7l3.5-3.5" : fold.fromRight ? "M6.5 1.5L3 5l3.5 3.5" : "M3.5 1.5L7 5l-3.5 3.5"
        }
    }
}
