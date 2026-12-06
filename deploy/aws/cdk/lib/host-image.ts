import { aws_ec2 as ec2 } from "aws-cdk-lib"

export function hostImage(imageId: string): ec2.IMachineImage {
  return {
    getImage: () => ({
      imageId,
      osType: ec2.OperatingSystemType.LINUX,
      userData: ec2.UserData.forLinux(),
    }),
  }
}

export const IMDS_V2_ONLY = {
  HttpEndpoint: "enabled",
  HttpTokens: "required",
  HttpPutResponseHopLimit: 1,
}
