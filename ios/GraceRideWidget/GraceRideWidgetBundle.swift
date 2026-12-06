import SwiftUI
import WidgetKit

@main
struct GraceRideWidgetBundle: WidgetBundle {
    var body: some Widget {
        GraceRideNextTripWidget()
        #if canImport(ActivityKit) && os(iOS)
        if #available(iOS 16.2, *) {
            GraceRideLiveActivity()
        }
        #endif
    }
}
